//! Forma: things to make. The start page opens with ready designs (a name tag, a box with its
//! lid, a phone stand); choosing one builds it through ordinary commands, as a sample is built,
//! and opens the Personalize card: the design's favourite parameters as sliders and a text
//! field, the print check, and the print file. Each is a plain parametric design underneath:
//! closing the card leaves every tool on it.
//!
//! A make is its command script (`crates/ui-egui/makes/<id>.json`, authoritative), its picture
//! beside it (rendered from the script with `ui.render`) and the range each control moves in.
//! Favourite parameters are the controls: a parameter's comment is its label.

use crate::SolveApp;
use egui::{Align2, Rect, Sense, pos2, vec2};
use serde_json::{Value, json};
use solidcraft_theme::Tokens;

/// The range a number control moves in, in its own unit, and its step.
pub struct Control {
    pub param: &'static str,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

pub struct Make {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    script: &'static str,
    picture: &'static [u8],
    /// The controls in the order the card shows them; a text parameter needs no range.
    pub controls: &'static [Control],
}

const fn range(param: &'static str, min: f64, max: f64, step: f64) -> Control {
    Control { param, min, max, step }
}

const fn text(param: &'static str) -> Control {
    Control { param, min: 0.0, max: 0.0, step: 0.0 }
}

const MAKES: &[Make] = &[
    Make {
        id: "nametag",
        name: "Name tag",
        about: "A key tag with your name raised on it",
        script: include_str!("../makes/nametag.json"),
        picture: include_bytes!("../makes/nametag.png"),
        controls: &[text("Name"), range("Length", 30.0, 140.0, 1.0), range("Height", 14.0, 40.0, 1.0), range("Thickness", 2.0, 6.0, 0.2)],
    },
    Make {
        id: "box",
        name: "Box with lid",
        about: "A box and the lid that fits it, side by side for printing",
        script: include_str!("../makes/box.json"),
        picture: include_bytes!("../makes/box.png"),
        controls: &[range("Width", 40.0, 200.0, 1.0), range("Depth", 40.0, 200.0, 1.0), range("Height", 15.0, 150.0, 1.0), range("Wall", 1.2, 3.0, 0.2)],
    },
    Make {
        id: "stand",
        name: "Phone stand",
        about: "A stand cut to your phone's thickness and the angle you like",
        script: include_str!("../makes/stand.json"),
        picture: include_bytes!("../makes/stand.png"),
        controls: &[range("Phone", 7.0, 20.0, 0.5), range("Angle", 50.0, 80.0, 1.0), range("Width", 40.0, 120.0, 1.0), range("Rest", 60.0, 140.0, 1.0)],
    },
];

pub fn makes() -> &'static [Make] {
    MAKES
}

impl Make {
    /// The commands that build it.
    pub fn script(&self) -> Value {
        serde_json::from_str(self.script).unwrap_or(Value::Null)
    }
}

/// One control on the card: a favourite parameter as the design holds it now.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    name: String,
    label: String,
    /// The parameter's unit: `mm`, `deg`, … or `text`.
    unit: String,
    /// A number parameter's value in its unit.
    value: f64,
    /// A text parameter's words.
    words: Option<String>,
    /// The expression it had when read, to go back to when a change cannot be built.
    was: String,
    min: f64,
    max: f64,
    step: f64,
}

#[derive(Default)]
pub struct State {
    /// The design a make was opened into and which make: the card belongs to that design.
    doc: Option<(u64, usize)>,
    /// The card is shown.
    pub open: bool,
    rows: Vec<Row>,
    /// The design revision the rows were read at.
    read_at: Option<(u64, u64)>,
    /// What the last change could not build, said on the card until the next change.
    error: Option<String>,
    /// The control being moved and the undo depth before its first change: a drag is one step back.
    merging: Option<(String, usize)>,
    /// Where the card stood last frame: it covers the view there.
    pub(crate) rect: Option<Rect>,
    /// The design whose view was framed again once the card stood over it.
    framed: Option<u64>,
    /// A control changed the design: frame it again when the pointer lets go.
    reframe: bool,
    /// The makes' pictures, loaded once.
    pub(crate) textures: Vec<Option<egui::TextureHandle>>,
}

/// The makes' pictures as textures, for the start page.
pub(crate) fn textures<'a>(app: &'a mut SolveApp, ctx: &egui::Context) -> &'a [Option<egui::TextureHandle>] {
    if app.makes.textures.len() != MAKES.len() {
        app.makes.textures = MAKES
            .iter()
            .map(|make| {
                let image = image::load_from_memory_with_format(make.picture, image::ImageFormat::Png).ok()?.to_rgba8();
                let size = [image.width() as usize, image.height() as usize];
                Some(ctx.load_texture(format!("make:{}", make.id), egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()), egui::TextureOptions::LINEAR))
            })
            .collect();
    }
    &app.makes.textures
}

/// Build a make and open it with its card.
pub fn open(app: &mut SolveApp, index: usize) -> bool {
    let Some(make) = MAKES.get(index) else { return false };
    let mut session = solidcraft_engine::Session::default();
    if let Err(e) = session.run_script(&make.script()) {
        app.set_status(format!("{}: {e}", make.name), true);
        return false;
    }
    session.doc_mut().name = app.tr_label(make.name).to_string();
    session.undo.clear();
    session.mark_saved();
    // As a sample is opened: the first frame of the view has its meshes.
    crate::open_meshing::session_world(&session).warm_meshes(|| true);
    if !crate::documents::adopt(app, session) {
        return false;
    }
    app.home.open = false;
    app.makes.doc = Some((app.session.uid, index));
    app.makes.open = true;
    app.makes.read_at = None;
    app.makes.error = None;
    app.makes.merging = None;
    app.makes.framed = None;
    true
}

/// Whether the active design is one a make was opened into, in the 3D view.
pub(crate) fn available(app: &SolveApp) -> bool {
    app.makes.doc.is_some_and(|(uid, _)| uid == app.session.uid) && !app.home.open && app.ui.tab != "SKETCH" && !crate::render_workspace::active(app)
}

/// Whether the Personalize card has the design now.
pub(crate) fn personalizing(app: &SolveApp) -> bool {
    app.makes.open && available(app)
}

/// Open the card again on the design it belongs to.
pub(crate) fn reopen(app: &mut SolveApp) {
    app.makes.open = true;
    app.makes.read_at = None;
}

fn unit_words(unit: &str) -> &str {
    match unit {
        "deg" => "°",
        "" | "text" => "",
        other => other,
    }
}

impl Row {
    fn shown(&self) -> String {
        let decimals = if self.step < 1.0 { 1 } else { 0 };
        let unit = unit_words(&self.unit);
        if unit == "°" { format!("{:.decimals$}°", self.value) } else { format!("{:.decimals$} {unit}", self.value).trim_end().to_string() }
    }

    fn expression(&self) -> String {
        match &self.words {
            Some(words) => words.clone(),
            None => format!("{} {}", self.value, self.unit).trim_end().to_string(),
        }
    }
}

/// Read the favourite parameters again when the design changed.
fn refresh(app: &mut SolveApp) {
    let now = (app.session.uid, app.session.revision);
    if app.makes.read_at == Some(now) {
        return;
    }
    let listed = app.session.execute("parameters.list", &json!({ "favorites": true })).ok();
    let index = app.makes.doc.map(|(_, index)| index);
    let controls = index.and_then(|i| MAKES.get(i)).map_or(&[][..], |make| make.controls);
    let mut rows: Vec<(usize, Row)> = listed
        .as_ref()
        .and_then(|v| v.get("parameters"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let name = p.get("name")?.as_str()?.to_string();
            let unit = p.get("unit").and_then(Value::as_str).unwrap_or("").to_string();
            let words = (unit == "text").then(|| p.get("text").and_then(Value::as_str).unwrap_or("").to_string());
            let value = p.get("display_value").and_then(Value::as_f64).unwrap_or(0.0);
            if words.is_none() && !value.is_finite() {
                return None;
            }
            let label = p.get("comment").and_then(Value::as_str).filter(|c| !c.trim().is_empty()).unwrap_or(&name).to_string();
            let place = controls.iter().position(|c| c.param == name);
            // A favourite with no range of its own moves between a quarter and four times itself.
            let (min, max, step) = match place.and_then(|i| controls.get(i)) {
                Some(c) if c.max > c.min => (c.min, c.max, c.step),
                _ => (value.abs() * 0.25, (value.abs() * 4.0).max(1.0), if value.abs() < 10.0 { 0.1 } else { 1.0 }),
            };
            let was = p.get("expression").and_then(Value::as_str).unwrap_or("").to_string();
            Some((place.unwrap_or(usize::MAX), Row { name, label, unit, value, words, was, min: min.min(value), max: max.max(value), step }))
        })
        .collect();
    rows.sort_by_key(|(place, _)| *place);
    app.makes.rows = rows.into_iter().map(|(_, row)| row).collect();
    app.makes.read_at = Some(now);
}

/// Set one parameter. A value the design cannot be built at is put back and said on the card;
/// the changes of one control, one after another, are a single step to undo.
fn apply(app: &mut SolveApp, row: &Row) {
    let expression = row.expression();
    if row.words.as_ref().is_some_and(|words| words.trim().is_empty()) {
        return;
    }
    let depth = app.session.undo.len();
    let start = app.makes.merging.as_ref().filter(|(name, at)| *name == row.name && *at <= depth).map_or(depth, |(_, at)| *at);
    let result = app.run("parameters.change", json!({ "name": row.name, "expression": expression }));
    let failed = match &result {
        Ok(v) => v.get("errors").and_then(Value::as_array).and_then(|errors| errors.first()).map(|e| e.get("error").and_then(Value::as_str).unwrap_or("").to_string()),
        Err(e) => Some(e.clone()),
    };
    app.makes.error = failed.map(|_| app.tr_label("That size cannot be built. Try another.").to_string());
    if app.makes.error.is_some() && result.is_ok() && !row.was.is_empty() {
        let _ = app.run("parameters.change", json!({ "name": row.name, "expression": row.was }));
    }
    if app.session.undo.len() > start + 1 {
        app.session.undo.truncate(start + 1);
    }
    app.makes.merging = Some((row.name.clone(), start));
    app.makes.read_at = None;
}

#[derive(Default)]
struct Asked {
    changed: Vec<Row>,
    close: bool,
    print: bool,
    details: bool,
}

/// The Personalize card: under the compass on a desktop, along the bottom of a phone, where the
/// tool dock otherwise stands.
pub(crate) fn show(app: &mut SolveApp, ctx: &egui::Context, rect: Rect) {
    let stood = app.makes.rect.take();
    if !personalizing(app) || (app.phone.on && (app.dialog.is_some() || app.phone.items)) {
        return;
    }
    refresh(app);
    let report = crate::print_check::report(app);
    let t = Tokens::get();
    let phone = app.phone.on;
    let (anchor, pivot, width) = if phone {
        (pos2(rect.center().x, rect.bottom() - t.space_8), Align2::CENTER_BOTTOM, rect.width() - t.space_8 * 2.0 - (t.space_8 + t.space_4) * 2.0)
    } else {
        let compass = crate::viewport::axis_rect(app, rect);
        (pos2(compass.right(), compass.bottom() + t.space_8), Align2::RIGHT_TOP, 272.0)
    };
    let title = app.makes.doc.and_then(|(_, index)| MAKES.get(index)).map_or("Personalize", |make| make.name);
    let mut rows = std::mem::take(&mut app.makes.rows);
    let mut asked = Asked::default();
    let mut plate = app.preferences.forma_plate;
    let error = app.makes.error.clone();
    let details = app.print_check.open;
    let now = {
        let app = &*app;
        crate::print_check::card(ctx, "forma_personalize", anchor, pivot, Some(width), |ui| {
            asked.close = header(ui, app.tr_label(title));
            ui.add_space(t.space_8);
            for row in &mut rows {
                if control(ui, row, phone) {
                    asked.changed.push(row.clone());
                }
                ui.add_space(if phone { t.space_2 } else { t.space_8 });
            }
            if let Some(error) = &error {
                note(ui, error, t.error);
                ui.add_space(t.space_8);
            }
            ui.add_space(t.space_4);
            match &report {
                // A phone keeps the check's line and the print file's button on one line.
                Some(report) if phone && !details => {
                    ui.horizontal(|ui| {
                        asked.details = crate::print_check::section(ui, app, report, false, &mut plate);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| asked.print = print_button(ui));
                    });
                }
                Some(report) => {
                    asked.details = crate::print_check::section(ui, app, report, details, &mut plate);
                    ui.add_space(t.space_8);
                    asked.print = print_button(ui);
                }
                None => asked.print = print_button(ui),
            }
        })
    };
    app.makes.rows = rows;
    app.makes.rect = Some(now);
    // The card covers part of the view: once it stands, the design is framed in what is left.
    if stood.is_some() && app.makes.framed != Some(app.session.uid) {
        app.makes.framed = Some(app.session.uid);
        app.fit_view();
    }
    if plate != app.preferences.forma_plate {
        app.preferences.forma_plate = plate;
    }
    if asked.details {
        app.print_check.open = !details;
    }
    for row in &asked.changed {
        apply(app, row);
        app.makes.reframe = true;
    }
    // A change of size is framed again once the finger or the button lets go: while a slider
    // is held, the design is seen growing and shrinking.
    if app.makes.reframe && !ctx.input(|i| i.pointer.any_down()) {
        app.makes.reframe = false;
        app.fit_view();
    }
    if asked.close {
        app.makes.open = false;
        app.makes.merging = None;
    }
    if asked.print {
        print_file(app);
    }
}

/// The print file at once: asked where to keep it, then written, with no dialog between.
fn print_file(app: &mut SolveApp) {
    let design = app.session.doc.name.clone();
    let name = crate::export_name::offered(app, None, &design);
    app.pick_save(&format!("{name}.3mf"), &["3mf"], move |app, path| {
        let Some(path) = path else { return };
        // Runs from the file picker's answer, outside the frame's language scope.
        let _language = solidcraft_ui_text::scope(&app.preferences.language);
        match write_print_file(app, &path) {
            Ok(_) => app.set_status(format!("{} {path}", app.tr_label("Print file saved:")), false),
            Err(e) => app.set_status(e, true),
        }
    });
}

/// Write the visible solid bodies as the 3MF Bambu Studio opens: each body an object of its
/// own, on filament slot 1, standing as it stands in the design with the lowest point on the
/// plate and the whole in the plate's middle. Returns how many objects it holds.
pub(crate) fn write_print_file(app: &SolveApp, path: &str) -> Result<usize, String> {
    use solidcraft_engine::io;
    let nothing = || app.tr_label("Nothing to print: the design has no visible solid body.").to_string();
    let world = app.session.world_state().map_err(|e| e.to_string())?;
    let hidden = &app.session.visibility.hidden_bodies;
    let shown: Vec<_> = world.bodies.iter().filter(|b| !b.is_surface() && !hidden.contains(&b.name)).collect();
    let meshes: Vec<_> = shown.iter().map(|b| b.mesh()).collect();
    let plate = app.preferences.forma_plate;
    let report = crate::print_check::measure(meshes.iter().map(|m| m.as_ref()), plate).ok_or_else(nothing)?;
    let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in meshes.iter().flat_map(|m| &m.positions) {
        (low, high) = ([low[0].min(p.x), low[1].min(p.y)], [high[0].max(p.x), high[1].max(p.y)]);
    }
    let origin = [low[0], low[1], report.floor];
    let at = [((plate[0] - (high[0] - low[0])) / 2.0).max(0.0), ((plate[1] - (high[1] - low[1])) / 2.0).max(0.0), 0.0];
    let painted = app.session.doc.painted(&world);
    let mut objects = Vec::new();
    for body in &shown {
        let part = io::slot_part(&painted, &body.name, 1.0, origin, at, 1, Default::default()).map_err(|e| format!("{}: {e}", body.name))?;
        objects.push(io::SlotObject { name: body.name.clone(), parts: vec![part] });
    }
    let bytes = io::write_3mf_slots(&objects, &app.session.doc.name).map_err(|e| e.to_string())?;
    io::vfs::write(path, &bytes).map_err(|e| format!("{path}: {e}"))?;
    Ok(objects.len())
}

/// What of Forma's floating cards covers the view: the Personalize card always, the print
/// check's pill and card and the assistant's chat for the pointer only (a pill is nothing to
/// frame a design around, and the chat comes and goes).
pub(crate) fn covering(app: &SolveApp, fitting: bool) -> impl Iterator<Item = Rect> {
    // On a phone the chat takes the top third of the view: a design is framed under it.
    let chat = app.assistant.rect.filter(|_| !fitting || (app.phone.on && app.assistant.open));
    app.makes.rect.into_iter().chain(app.print_check.rect.filter(|_| !fitting)).chain(chat)
}

fn print_button(ui: &mut egui::Ui) -> bool {
    let button = crate::ui_kit::primary_button(ui, "Get the print file");
    solidcraft_ui_registry::publish_handle("make:print", button.rect.center());
    button.clicked()
}

/// The card's top line: the make's name after a small "Personalize", and the button that puts
/// the card away, leaving the design with every tool on it.
fn header(ui: &mut egui::Ui, title: &str) -> bool {
    let t = Tokens::get();
    let caption = ui.painter().layout_no_wrap(
        solidcraft_ui_text::tr_label("Personalize").to_uppercase(),
        crate::ui_kit::type_face::semibold(t.font_micro),
        t.text_dim,
    );
    let name = ui.painter().layout_no_wrap(title.to_owned(), crate::ui_kit::type_face::semibold(t.font_label), t.text);
    let side = ui.spacing().interact_size.y.clamp(24.0, 36.0);
    let height = (caption.size().y + t.space_2 + name.size().y).max(side);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter().galley(rect.min, caption.clone(), t.text_dim);
    ui.painter().galley(pos2(rect.left(), rect.top() + caption.size().y + t.space_2), name, t.text);
    let close = Rect::from_center_size(pos2(rect.right() - side / 2.0, rect.center().y), vec2(side, side));
    solidcraft_ui_registry::publish_handle("make:close", close.center());
    crate::ui_kit::quiet_icon_button_at(ui, close, "close", "Close").clicked()
}

/// One control. On a desktop its label and value stand on a line with the slider or the text
/// field under it; on a phone all of it is one line, the card being what hides the model.
fn control(ui: &mut egui::Ui, row: &mut Row, phone: bool) -> bool {
    let t = Tokens::get();
    let label = ui.painter().layout_no_wrap(solidcraft_ui_text::tr_label(&row.label).to_owned(), crate::ui_kit::type_face::medium(t.font_small), t.text);
    let value = (row.words.is_none()).then(|| ui.painter().layout_no_wrap(row.shown(), egui::FontId::proportional(t.font_small), t.text_dim));
    let handle = format!("make:control:{}", row.name);
    if !phone {
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), label.size().y + t.space_4), Sense::hover());
        ui.painter().galley(line.min, label, t.text);
        if let Some(value) = value {
            ui.painter().galley(pos2(line.right() - value.size().x, line.top()), value, t.text_dim);
        }
        let changed = editor(ui, row);
        solidcraft_ui_registry::publish_handle(&handle, pos2(line.center().x, line.bottom() + ui.spacing().interact_size.y / 2.0));
        return changed;
    }
    let whole = ui.available_width();
    let height = ui.spacing().interact_size.y;
    let (label_width, value_width) = ((whole * 0.34).round(), if value.is_some() { 60.0 } else { 0.0 });
    let mut changed = false;
    ui.horizontal(|ui| {
        let (cell, _) = ui.allocate_exact_size(vec2(label_width, height), Sense::hover());
        ui.painter().with_clip_rect(cell).galley(pos2(cell.left(), cell.center().y - label.size().y / 2.0), label, t.text);
        let middle = (whole - label_width - value_width).max(60.0);
        let inner = ui.allocate_ui(vec2(middle, height), |ui| {
            ui.set_width(middle);
            editor(ui, row)
        });
        changed = inner.inner;
        solidcraft_ui_registry::publish_handle(&handle, inner.response.rect.center());
        if let Some(value) = value {
            let (cell, _) = ui.allocate_exact_size(vec2(value_width, height), Sense::hover());
            ui.painter().galley(pos2(cell.right() - value.size().x, cell.center().y - value.size().y / 2.0), value, t.text_dim);
        }
    });
    changed
}

/// The slider of a number control or the field of a text one. True when it changed the value.
fn editor(ui: &mut egui::Ui, row: &mut Row) -> bool {
    match &mut row.words {
        Some(words) => crate::ui_kit::text_field(ui, words, "").1,
        None => {
            let options = crate::ui_kit::Slider { step: Some(row.step), show_value: false, ..Default::default() };
            let before = row.value;
            crate::ui_kit::slider(ui, &mut row.value, row.min..=row.max, options).changed() && row.value != before
        }
    }
}

fn note(ui: &mut egui::Ui, words: &str, color: egui::Color32) {
    let t = Tokens::get();
    let galley = ui.painter().layout(words.to_owned(), egui::FontId::proportional(t.font_small), color, ui.available_width());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), Sense::hover());
    ui.painter().galley(rect.min, galley, color);
}

/// The control channel's `ui.make`: the makes; `open` builds one (by id or index) and shows its
/// card; `set` changes controls as the card does; `card` shows or hides the card; `print` writes
/// the print file to a path.
pub(crate) fn control_channel(app: &mut SolveApp, p: &Value) -> Result<Value, String> {
    if let Some(which) = p.get("open") {
        let index = which
            .as_u64()
            .map(|i| i as usize)
            .or_else(|| which.as_str().and_then(|id| MAKES.iter().position(|m| m.id == id)))
            .ok_or("ui.make: `open` is a make's id or index")?;
        if !open(app, index) {
            return Err(app.status.as_ref().map_or_else(|| "ui.make: the make could not be opened".to_string(), |(text, _, _)| text.clone()));
        }
    }
    if let Some(card) = p.get("card").and_then(Value::as_bool) {
        app.makes.open = card;
        app.makes.read_at = None;
    }
    if let Some(set) = p.get("set").and_then(Value::as_object) {
        refresh(app);
        for (name, value) in set {
            let Some(mut row) = app.makes.rows.iter().find(|row| row.name == *name).cloned() else {
                return Err(format!("ui.make: no control `{name}`"));
            };
            match (&mut row.words, value) {
                (Some(words), Value::String(text)) => *words = text.clone(),
                (None, v) if v.is_number() => row.value = v.as_f64().unwrap_or(row.value).clamp(row.min, row.max),
                _ => return Err(format!("ui.make: `{name}` takes {}", if row.words.is_some() { "text" } else { "a number" })),
            }
            apply(app, &row);
            refresh(app);
        }
    }
    let printed = match p.get("print").and_then(Value::as_str) {
        Some(path) => Some(write_print_file(app, path)?),
        None => None,
    };
    refresh(app);
    Ok(json!({
        "printed": printed,
        "makes": MAKES.iter().map(|m| json!({ "id": m.id, "name": m.name, "about": m.about })).collect::<Vec<_>>(),
        "active": app.makes.doc.filter(|(uid, _)| *uid == app.session.uid).and_then(|(_, i)| MAKES.get(i)).map(|m| m.id),
        "card": personalizing(app),
        "error": app.makes.error,
        "controls": app.makes.rows.iter().map(|row| json!({
            "name": row.name, "label": row.label, "unit": row.unit, "value": row.words.clone().map_or(json!(row.value), Value::String),
            "min": row.min, "max": row.max, "step": row.step,
        })).collect::<Vec<_>>(),
    }))
}
