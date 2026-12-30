//! Forma: the print check. While a design is modelled, Forma keeps reading it the way a printer
//! will meet it: does it fit the plate, does something flat sit on the plate, and what hangs in
//! the air and will want supports. A pill under the compass says how it stands; a tap opens the
//! card with each answer in a sentence and paints what overhangs on the model
//! (`viewport-gpu`'s `overhang_uniform`).
//!
//! It reads the bodies as they stand, Z up, the lowest point as the plate: the same picture a
//! slicer starts from. The numbers come from the display mesh, as a report to read; nothing in
//! the model is decided by them.

use crate::SolveApp;
use egui::{Align2, Color32, Rect, Sense, pos2, vec2};
use solidcraft_theme::Tokens;

/// A face looking down more than this many degrees below level hangs in the air. A little past
/// 45, so a 45° chamfer, drawn to print without supports, is not called an overhang.
pub(crate) const ANGLE: f64 = 45.8;
/// How far above the lowest point (mm) still counts as lying on the plate.
const FLOOR_SLACK: f64 = 0.05;
/// Overhangs up to this area (mm²) are the top of a small hole or a short bridge: said, not warned of.
const SMALL_OVERHANG: f64 = 30.0;
/// The least flat area (mm²) on the plate that holds a print down.
const MIN_CONTACT: f64 = 15.0;
/// The card's width, open.
const CARD_WIDTH: f32 = 264.0;

/// What the printer will meet: the visible solid bodies as they stand.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Report {
    /// Bodies read.
    pub bodies: usize,
    /// Their size along X, Y and Z, mm.
    pub size: [f64; 3],
    /// The lowest point, mm: where the plate is.
    pub floor: f64,
    /// Area looking down past [`ANGLE`] above the plate, mm².
    pub overhang: f64,
    /// Area lying flat on the plate, mm².
    pub contact: f64,
    /// The plate it was read against: X, Y and the height above it, mm.
    pub plate: [f64; 3],
}

/// How a design stands for printing, worst first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    TooBig,
    NotFlat,
    Supports,
    Ready,
}

impl Report {
    /// Whether it fits the plate, turned a quarter if that helps.
    pub fn fits(&self) -> bool {
        let ([x, y, z], [px, py, pz]) = (self.size, self.plate);
        let slack = 1e-6;
        z <= pz + slack && ((x <= px + slack && y <= py + slack) || (x <= py + slack && y <= px + slack))
    }

    /// How much longer than the plate its worst side is, mm (0 when it fits).
    pub fn over(&self) -> f64 {
        let ([x, y, z], [px, py, pz]) = (self.size, self.plate);
        let flat = |a: f64, b: f64| (a - px).max(b - py).max(0.0);
        flat(x, y).min(flat(y, x)).max(z - pz).max(0.0)
    }

    pub fn flat(&self) -> bool {
        self.contact >= MIN_CONTACT
    }

    /// Whether what overhangs is more than a small hole's top.
    pub fn needs_supports(&self) -> bool {
        self.overhang > SMALL_OVERHANG
    }

    pub fn verdict(&self) -> Verdict {
        if !self.fits() {
            Verdict::TooBig
        } else if !self.flat() {
            Verdict::NotFlat
        } else if self.needs_supports() {
            Verdict::Supports
        } else {
            Verdict::Ready
        }
    }
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Ready => "Ready to print",
            Verdict::Supports => "Needs supports",
            Verdict::NotFlat => "Not flat on the plate",
            Verdict::TooBig => "Too big for the plate",
        }
    }

    fn color(self, t: &Tokens) -> Color32 {
        match self {
            Verdict::Ready => t.form_success,
            Verdict::Supports => t.warning,
            Verdict::NotFlat | Verdict::TooBig => t.error,
        }
    }
}

/// Read triangle meshes standing in the world (Z up) against `plate`. None for no triangles.
pub fn measure<'a>(meshes: impl IntoIterator<Item = &'a solidcraft_engine::geom::Mesh>, plate: [f64; 3]) -> Option<Report> {
    let meshes: Vec<_> = meshes.into_iter().filter(|m| !m.triangles.is_empty()).collect();
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in meshes.iter().flat_map(|m| &m.positions) {
        for (k, v) in [p.x, p.y, p.z].into_iter().enumerate() {
            if v.is_finite() {
                lo[k] = lo[k].min(v);
                hi[k] = hi[k].max(v);
            }
        }
    }
    if !lo.iter().chain(&hi).all(|v| v.is_finite()) {
        return None;
    }
    let floor = lo[2];
    let down = -(ANGLE.to_radians().sin());
    let (mut overhang, mut contact) = (0.0, 0.0);
    for m in &meshes {
        for t in &m.triangles {
            let [Some(a), Some(b), Some(c)] = t.map(|i| m.positions.get(i as usize)) else { continue };
            let (u, v) = ([b.x - a.x, b.y - a.y, b.z - a.z], [c.x - a.x, c.y - a.y, c.z - a.z]);
            let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            let twice = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if !(twice.is_finite() && twice > 1e-12) || n[2] / twice > down {
                continue;
            }
            if a.z.max(b.z).max(c.z) <= floor + FLOOR_SLACK {
                contact += twice / 2.0;
            } else {
                overhang += twice / 2.0;
            }
        }
    }
    Some(Report { bodies: meshes.len(), size: [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]], floor, overhang, contact, plate })
}

#[derive(Default)]
pub struct State {
    /// The card is open (and the overhangs painted).
    pub open: bool,
    /// The last reading and what it was read from: the design, its revision, the hidden bodies
    /// and the plate.
    read: Option<(Key, Option<Report>)>,
    /// Where the pill or the card stood last frame: it covers the view there.
    pub(crate) rect: Option<Rect>,
}

type Key = (u64, u64, usize, [u64; 3]);

fn key(app: &SolveApp) -> Key {
    (app.session.uid, app.session.revision, app.session.visibility.hidden_bodies.len(), app.preferences.forma_plate.map(f64::to_bits))
}

/// The design's reading, made again only when the design, what is shown or the plate changed.
pub(crate) fn report(app: &mut SolveApp) -> Option<Report> {
    let now = key(app);
    if let Some((was, report)) = &app.print_check.read
        && *was == now
    {
        return report.clone();
    }
    let report = read(app);
    app.print_check.read = Some((now, report.clone()));
    report
}

fn read(app: &SolveApp) -> Option<Report> {
    let world = app.session.world_state().ok()?;
    let hidden = &app.session.visibility.hidden_bodies;
    let meshes: Vec<_> = world.bodies.iter().filter(|b| !b.is_surface() && !hidden.contains(&b.name)).map(|b| b.mesh()).collect();
    measure(meshes.iter().map(|m| m.as_ref()), app.preferences.forma_plate)
}

/// Whether the check has something to say here: a design in the 3D view, with a solid in it.
fn present(app: &SolveApp) -> bool {
    !app.home.open && app.ui.tab != "SKETCH" && !crate::render_workspace::active(app)
}

/// The shader's uniform while the overhangs are painted: the card is open, or the design is
/// being personalized, and something does hang in the air.
pub(crate) fn uniform(app: &SolveApp) -> Option<[f32; 8]> {
    if !(present(app) && (app.print_check.open || crate::makes::personalizing(app))) {
        return None;
    }
    let (was, report) = app.print_check.read.as_ref()?;
    let report = report.as_ref().filter(|r| *was == key(app) && r.overhang > 0.0)?;
    Some(solidcraft_viewport_gpu::view::overhang_uniform(ANGLE, report.floor + FLOOR_SLACK))
}

/// The pill under the compass and, open, its card.
pub(crate) fn show(app: &mut SolveApp, ctx: &egui::Context, rect: Rect) {
    app.print_check.rect = None;
    // On a phone a command's sheet, the item lists and the assistant's chat have the view; the
    // Personalize card carries the check itself.
    let covered = (app.phone.on && (app.dialog.is_some() || app.phone.items)) || crate::makes::personalizing(app) || crate::assistant::over_the_top(app);
    if !present(app) || covered {
        return;
    }
    let Some(report) = report(app) else {
        app.print_check.open = false;
        return;
    };
    let t = Tokens::get();
    let compass = crate::viewport::axis_rect(app, rect);
    let anchor = pos2(compass.right(), compass.bottom() + t.space_8);
    let open = app.print_check.open;
    let (mut toggle, mut personalize) = (false, false);
    let mut plate = app.preferences.forma_plate;
    // A design a make was opened into, its card put away: the way back to the card.
    let made = crate::makes::available(app);
    let width = open.then(|| CARD_WIDTH.min(rect.width() - t.space_16 * 2.0));
    let stood = {
        let app = &*app;
        card(ctx, "forma_print_check", anchor, Align2::RIGHT_TOP, width, |ui| {
            toggle = section(ui, app, &report, open, &mut plate);
            if made {
                ui.add_space(t.space_4);
                personalize = link(ui, "Personalize", "print:personalize");
            }
        })
    };
    app.print_check.rect = Some(stood);
    if toggle {
        app.print_check.open = !open;
    }
    if personalize {
        crate::makes::reopen(app);
    }
    if plate != app.preferences.forma_plate {
        app.preferences.forma_plate = plate;
    }
}

/// One of Forma's floating cards over the view, hugging what is in it or `width` wide inside
/// its padding. Returns where it stood.
pub(crate) fn card(ctx: &egui::Context, id: &'static str, anchor: egui::Pos2, pivot: Align2, width: Option<f32>, add: impl FnOnce(&mut egui::Ui)) -> Rect {
    let t = Tokens::get();
    let shown = crate::ui_kit::Container::navigation_card(ctx, egui::Id::unique(id), anchor, pivot, |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        // The card's ground is see-through, for the compass; words over a model need a solid one.
        let ground = ui.painter().add(egui::Shape::Noop);
        let inner = ui.horizontal_top(|ui| {
            ui.add_space(t.space_8);
            ui.vertical(|ui| {
                ui.add_space(t.space_4);
                if let Some(width) = width {
                    ui.set_width(width.max(120.0));
                }
                add(ui);
                ui.add_space(t.space_4);
            });
            ui.add_space(t.space_8);
        });
        ui.painter().set(ground, egui::epaint::RectShape::filled(inner.response.rect.expand(1.0), t.radius_md, t.overlay.to_opaque()));
    });
    shown.response.rect
}

/// The check as a card's section: its line and, open, the answers and the plate. True when the
/// line was pressed, to open or close it.
pub(crate) fn section(ui: &mut egui::Ui, app: &SolveApp, report: &Report, open: bool, plate: &mut [f64; 3]) -> bool {
    let t = Tokens::get();
    let toggle = heading(ui, report, open);
    if open {
        ui.add_space(t.space_8);
        rows(ui, app, report);
        ui.add_space(t.space_8);
        plate_fields(ui, plate);
    }
    toggle
}

/// A line of the pill that is a button: its words in the accent.
fn link(ui: &mut egui::Ui, words: &str, handle: &str) -> bool {
    let t = Tokens::get();
    let galley = ui.painter().layout_no_wrap(solidcraft_ui_text::tr_label(words).to_owned(), crate::ui_kit::type_face::semibold(t.font_small), t.accent);
    let height = galley.size().y.max(ui.spacing().interact_size.y.min(28.0));
    let (row, response) = ui.allocate_exact_size(vec2(galley.size().x, height), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    solidcraft_ui_registry::publish_handle(handle, row.center());
    if response.hovered() {
        ui.painter().rect_filled(row.expand2(vec2(t.space_4, 0.0)), t.radius_sm, t.hover);
    }
    ui.painter().galley(pos2(row.left(), row.center().y - galley.size().y / 2.0), galley, t.accent);
    response.clicked()
}

/// The pill's line: a dot in the verdict's colour and its words; the whole line is the button
/// that opens and closes the card.
fn heading(ui: &mut egui::Ui, report: &Report, open: bool) -> bool {
    let t = Tokens::get();
    let verdict = report.verdict();
    let font = crate::ui_kit::type_face::semibold(t.font_small);
    let words = ui.painter().layout_no_wrap(solidcraft_ui_text::tr_label(verdict.label()).to_owned(), font, t.text);
    let dot = t.space_8;
    let height = words.size().y.max(ui.spacing().interact_size.y.min(28.0));
    let chevron = if open { t.space_16 } else { 0.0 };
    let width = if open { ui.available_width() } else { dot + t.space_8 + words.size().x + t.space_4 + chevron };
    let (row, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, verdict.label()));
    solidcraft_ui_registry::publish_handle("print:check", row.center());
    if response.hovered() {
        ui.painter().rect_filled(row.expand2(vec2(t.space_4, 0.0)), t.radius_sm, t.hover);
    }
    ui.painter().circle_filled(pos2(row.left() + dot / 2.0, row.center().y), dot / 2.0, verdict.color(&t));
    ui.painter().galley(pos2(row.left() + dot + t.space_8, row.center().y - words.size().y / 2.0), words, t.text);
    if open {
        let mark = Rect::from_center_size(pos2(row.right() - t.space_8, row.center().y), vec2(16.0, 16.0));
        crate::icons::paint_icon(ui.painter(), mark, "close", 0.7);
    }
    response.clicked()
}

/// The card's answers, one a row: the size against the plate, what lies on the plate, what hangs.
fn rows(ui: &mut egui::Ui, app: &SolveApp, report: &Report) {
    let t = Tokens::get();
    let _ = app;
    let size = format!("{} × {} × {} mm", mm(report.size[0]), mm(report.size[1]), mm(report.size[2]));
    let (fits, fit_words) = if report.fits() {
        (true, "Fits the plate.".to_string())
    } else {
        (false, format!("Longer than the plate by {} mm.", mm(report.over())))
    };
    row(ui, if fits { t.form_success } else { t.error }, "Size", &format!("{size}. {fit_words}"), "print:row:size");
    let (flat, flat_words) = if report.flat() {
        (true, format!("{} lie flat on the plate.", area(report.contact)))
    } else {
        (false, "Nothing flat lies on the plate. Turn it onto a flat face.".to_string())
    };
    row(ui, if flat { t.form_success } else { t.error }, "On the plate", &flat_words, "print:row:plate");
    let (color, hang_words) = if report.overhang <= 0.5 {
        (t.form_success, "Nothing hangs in the air.".to_string())
    } else if !report.needs_supports() {
        (t.form_success, format!("Small ones only ({}), usually fine.", area(report.overhang)))
    } else {
        (t.warning, format!("{} hang in the air and want supports: red on the model.", area(report.overhang)))
    };
    row(ui, color, "Overhangs", &hang_words, "print:row:overhangs");
}

/// A length in mm to a tenth, without a needless `.0`.
fn mm(v: f64) -> String {
    let text = format!("{v:.1}");
    text.strip_suffix(".0").map_or(text.clone(), str::to_owned)
}

/// An area in mm², to a whole number once it is large enough not to matter.
fn area(mm2: f64) -> String {
    if mm2 >= 100.0 { format!("{:.0} mm²", mm2) } else { format!("{:.1} mm²", mm2) }
}

fn row(ui: &mut egui::Ui, color: Color32, title: &str, words: &str, handle: &str) {
    let t = Tokens::get();
    let dot = t.space_8;
    let inset = dot + t.space_8;
    let width = (ui.available_width() - inset).max(40.0);
    let title = ui.painter().layout_no_wrap(solidcraft_ui_text::tr_label(title).to_owned(), crate::ui_kit::type_face::semibold(t.font_small), t.text);
    let words = ui.painter().layout(words.to_owned(), egui::FontId::proportional(t.font_small), t.text_dim, width);
    let height = title.size().y + t.space_2 + words.size().y + t.space_8;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    solidcraft_ui_registry::publish_handle(handle, rect.center());
    ui.painter().circle_filled(pos2(rect.left() + dot / 2.0, rect.top() + title.size().y / 2.0), dot / 2.0, color);
    let x = rect.left() + inset;
    let below = rect.top() + title.size().y + t.space_2;
    ui.painter().galley(pos2(x, rect.top()), title, t.text);
    ui.painter().galley(pos2(x, below), words, t.text_dim);
}

/// The plate the design is read against: its two sides and the height above it.
fn plate_fields(ui: &mut egui::Ui, plate: &mut [f64; 3]) {
    let t = Tokens::get();
    let caption = ui.painter().layout_no_wrap(
        solidcraft_ui_text::tr_label("Plate").to_uppercase(),
        crate::ui_kit::type_face::semibold(t.font_micro),
        t.text_dim,
    );
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), caption.size().y + t.space_4), Sense::hover());
    ui.painter().galley(rect.min, caption, t.text_dim);
    let gap = t.space_4;
    let each = ((ui.available_width() - gap * 2.0) / 3.0).max(40.0);
    let height = ui.spacing().interact_size.y;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for value in plate.iter_mut() {
            ui.allocate_ui(vec2(each, height), |ui| {
                ui.set_width(each);
                crate::ui_kit::compact_number_field(ui, value, 40.0..=2000.0, 1.0, " mm");
            });
        }
    });
}

/// The control channel's `ui.print_check`: the reading, its verdict, and the card open or shut.
pub(crate) fn control(app: &mut SolveApp, open: Option<bool>, plate: Option<[f64; 3]>) -> serde_json::Value {
    if let Some(plate) = plate.filter(|p| p.iter().all(|v| v.is_finite() && *v > 0.0)) {
        app.preferences.forma_plate = plate;
    }
    if let Some(open) = open {
        app.print_check.open = open;
    }
    let report = report(app);
    serde_json::json!({
        "open": app.print_check.open,
        "verdict": report.as_ref().map(Report::verdict),
        "label": report.as_ref().map(|r| r.verdict().label()),
        "report": report,
    })
}
