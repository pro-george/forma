//! Forma: the phone interface. A window narrower than [`MAX_WIDTH`] is a phone held upright, and
//! the desktop's chrome (title bar with menus, ribbon, docked panels, history strip) has no room
//! there and no pointer to hover it. The phone gets its own, built for a thumb:
//!
//! - a slim bar on top: Home, the design's name, Undo, Redo, Items and a menu (new, open, save,
//!   export, workspace, settings);
//! - the model over the whole screen;
//! - a dock at the bottom: a row of groups and under it the group's tools, as wide as what is in
//!   it and scrolled sideways past the screen's width.
//!   It follows what is being done: the design's tools, the Architecture workspace's, or the
//!   sketch's with Finish Sketch beside the groups;
//! - command dialogs as a sheet over the bottom of the screen, in the dock's place, with
//!   finger-sized controls ([`solidcraft_theme::Tokens::touch`]);
//! - Items shows the browser and the history in place of the dock.
//!
//! The dock offers the tools that work with a finger. Everything else (surfaces, sheet metal,
//! assemblies, rendering, plugins, the shortcut editor) stays a desktop tool: a design that uses
//! them still opens and shows here. Navigation by touch is in `navigation`.

use egui::{Align2, Id, Rect, Sense, pos2, vec2};
use solidcraft_theme::Tokens;

use crate::SolveApp;
use crate::ui_kit::{Container, Edge, Surface};

/// A window narrower than this many points gets the phone interface.
pub(crate) const MAX_WIDTH: f32 = 600.0;
/// The top bar.
const BAR_HEIGHT: f32 = 48.0;
/// The side of a square touch target.
const TARGET: f32 = 44.0;
/// One tool in the dock, its icon over its name: the least it takes (a long word widens it).
const TOOL: egui::Vec2 = vec2(66.0, 64.0);
/// The row of groups.
const GROUPS_HEIGHT: f32 = 36.0;

/// What the phone interface keeps between frames.
#[derive(Default)]
pub(crate) struct State {
    /// The phone interface is shown this frame.
    pub on: bool,
    /// On or off whatever the window's width (the control channel's `ui.phone`).
    pub forced: Option<bool>,
    /// The browser and the history are shown in place of the dock.
    pub items: bool,
    /// The menu under the bar's last button is open.
    menu: bool,
    /// The dock's chosen group, for each set of groups.
    group: [usize; 3],
    /// The group for what is selected ("FACE", "EDGE", "BODY") as of last frame, and whether it
    /// is the chosen one: it comes forward when the kind of selection changes.
    context: &'static str,
    context_on: bool,
    /// The desktop's own choice of browser and history, put back when the window widens.
    desktop_panels: Option<(bool, bool)>,
    /// Where the dock was drawn.
    pub dock: Option<Rect>,
}

/// A dock group: its name (a ribbon section's, so it is already translated) and its commands.
type Group = (&'static str, &'static [&'static str]);

const DESIGN: &[Group] = &[
    ("CREATE", &["sketch.create", "solid.extrude", "solid.revolve", "solid.hole", "solid.box", "solid.cylinder", "solid.sphere"]),
    (
        "MODIFY",
        &[
            "solid.press_pull",
            "solid.fillet",
            "solid.chamfer",
            "solid.shell",
            "solid.move",
            "solid.combine",
            "solid.mirror",
            "solid.pattern.rectangular",
            "solid.pattern.circular",
            "solid.scale",
            "solid.remove",
        ],
    ),
    ("INSPECT", &["inspect.measure", "inspect.section", "view.fit", "view.home"]),
];

const ARCHITECTURE: &[Group] = &[
    ("PLAN", &["arch.level", "sketch.create"]),
    ("STRUCTURE", &["arch.wall", "arch.slab", "arch.roof"]),
    ("OPENINGS", &["arch.door", "arch.window"]),
    ("ELEMENT", &["arch.edit", "arch.delete"]),
    ("PRINT", &["arch.maquette"]),
    ("INSPECT", &["inspect.measure", "inspect.section", "view.fit", "view.home"]),
];

const SKETCH: &[Group] = &[
    ("CREATE", &["sketch.line", "sketch.rectangle.two_point", "sketch.circle.center", "sketch.arc.three_point", "sketch.construction_line"]),
    ("MODIFY", &["sketch.trim", "sketch.offset", "sketch.fillet", "sketch.mirror"]),
    (
        "CONSTRAIN",
        &[
            "sketch.dimension",
            "sketch.constraint.horizontal_vertical",
            "sketch.constraint.coincident",
            "sketch.constraint.tangent",
            "sketch.constraint.equal",
            "sketch.constraint.parallel",
            "sketch.constraint.perpendicular",
        ],
    ),
];

/// What the dock offers first for a selection: the tools that act on that kind of thing, so a
/// tap on the model is followed by what can be done to it.
const FACE: Group = ("FACE", &["solid.press_pull", "sketch.create", "solid.shell", "solid.hole", "inspect.measure"]);
const EDGE: Group = ("EDGE", &["solid.fillet", "solid.chamfer", "inspect.measure"]);
const BODY: Group = ("BODY", &["solid.move", "solid.combine", "solid.mirror", "solid.scale", "solid.remove", "inspect.measure"]);

/// The menu's rows: a File menu row id ([`crate::toolbar::run_file_row`]), or one of this menu's own.
const MENU: &[(&str, &str)] = &[
    ("new", "ui.new_design"),
    ("open", "ui.open"),
    ("save", "ui.save"),
    ("download", "Download design"),
    ("", ""),
    ("file.export_3mf", "Export 3MF…"),
    ("file.export_stl", "Export STL…"),
    ("file.export_step", "Export STEP…"),
    ("", ""),
    ("workspace", ""),
    ("settings", "ui.preferences"),
];

/// Decide whether this frame is a phone's, and set the theme's dimensions to match. Before
/// anything is laid out.
pub(crate) fn begin(app: &mut SolveApp, ctx: &egui::Context) {
    let width = ctx.content_rect().width();
    let on = !app.embedded && !app.embed_editor && app.phone.forced.unwrap_or(width.is_finite() && width > 0.0 && width < MAX_WIDTH);
    if on != app.phone.on {
        app.phone.on = on;
        if on {
            app.phone.desktop_panels = Some((app.ui.show_browser, app.ui.show_timeline));
        } else if let Some((browser, timeline)) = app.phone.desktop_panels.take() {
            (app.ui.show_browser, app.ui.show_timeline) = (browser, timeline);
        }
        app.phone.items = false;
        app.phone.menu = false;
    }
    if on {
        // The browser and the history take the screen together, when asked for.
        (app.ui.show_browser, app.ui.show_timeline) = (app.phone.items, app.phone.items);
    } else {
        app.phone.dock = None;
    }
    if solidcraft_theme::set_touch(on.then_some(width)) {
        ctx.request_repaint();
    }
    // Where the command's sheet stood last frame, for what stands on it (`sheet`).
    let sheet = app.viewport.dialog_rect.filter(|_| on && app.dialog.is_some());
    ctx.data_mut(|d| match sheet {
        Some(rect) => {
            d.insert_temp(sheet_id(), rect);
        }
        None => d.remove::<Rect>(sheet_id()),
    });
}

fn sheet_id() -> Id {
    Id::unique("forma_phone_sheet")
}

/// The open command's sheet on a phone, as it stood last frame.
pub(crate) fn sheet(ctx: &egui::Context) -> Option<Rect> {
    ctx.data(|d| d.get_temp::<Rect>(sheet_id()))
}

/// The phone's bar, in place of the desktop's application bar.
pub(crate) fn top_bar(app: &mut SolveApp, ui: &mut egui::Ui) {
    let t = Tokens::get();
    let ctx = ui.ctx().clone();
    let bar = Container::new(&ctx, Surface::ApplicationBar).edge("forma_phone_bar", Edge::Top);
    let frame = Container::new(&ctx, Surface::ApplicationBar).edge_frame(t.app_bar);
    let mut pressed: Option<&'static str> = None;
    let mut menu_anchor = pos2(0.0, BAR_HEIGHT);
    Container::new(&ctx, Surface::ApplicationBar).show_edge(ui, bar.exact_size(BAR_HEIGHT).show_separator_line(false), frame, |ui| {
        let r = ui.max_rect();
        let idle = !app.file_load_holds();
        let design = !app.home.open && idle;
        let slot = |x: f32| Rect::from_center_size(pos2(x, r.center().y), vec2(TARGET, TARGET));
        let half = TARGET / 2.0;
        let left = r.left() + t.space_2 + half;
        if bar_button(ui, slot(left), "home", app.tr("ui.start_page"), idle && !app.home.open, false) {
            pressed = Some("home");
        }
        let mut x = r.right() - t.space_2 - half;
        if bar_button(ui, slot(x), "menu", app.tr("ui.file"), idle, app.phone.menu) {
            pressed = Some("menu");
        }
        menu_anchor = pos2(r.right() - t.space_8, r.bottom() + t.space_4);
        x -= TARGET;
        if bar_button(ui, slot(x), "folder", app.tr("ui.browser"), design, app.phone.items) {
            pressed = Some("items");
        }
        x -= TARGET;
        if bar_button(ui, slot(x), "redo", app.tr("ui.redo"), design && !app.session.redo.is_empty(), false) {
            pressed = Some("redo");
        }
        x -= TARGET;
        if bar_button(ui, slot(x), "undo", app.tr("ui.undo"), design && !app.session.undo.is_empty(), false) {
            pressed = Some("undo");
        }
        // The assistant's chat opens from the bar: it stands under it, clear of the keyboard.
        if crate::assistant::available(app) {
            x -= TARGET;
            if bar_button(ui, slot(x), "assistant", app.tr_label("Ask Forma"), design, app.assistant.open) {
                pressed = Some("assistant");
            }
        }
        // The design's name between the two ends, cut short when it has no room.
        let title = Rect::from_min_max(pos2(left + half + t.space_4, r.top()), pos2(x - half - t.space_4, r.bottom()));
        if design && title.width() > t.space_24 {
            let name = app.session.doc.name.clone();
            crate::ui_kit::paint_text(ui, title, &name, crate::ui_kit::type_face::semibold(t.font_heading), t.app_bar_text, false);
        }
    });
    match pressed {
        Some("home") => {
            let revision = app.session.revision;
            app.home.show(revision);
            crate::panel_runtime::hide_app_host(app);
            app.phone.items = false;
        }
        Some("menu") => app.phone.menu = !app.phone.menu,
        Some("items") => app.phone.items = !app.phone.items,
        Some("undo") => crate::toolbar::FileAction::Undo.run(app),
        Some("assistant") => {
            app.assistant.open = !app.assistant.open;
            app.phone.items = false;
        }
        Some("redo") => crate::toolbar::FileAction::Redo.run(app),
        _ => {}
    }
    if app.phone.menu && pressed != Some("menu") {
        menu(app, &ctx, menu_anchor);
    }
}

/// One of the bar's buttons, drawn in the bar's own colours. `icon` "menu" is the three dots.
fn bar_button(ui: &mut egui::Ui, rect: Rect, icon: &str, name: &str, enabled: bool, on: bool) -> bool {
    let t = Tokens::get();
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, ui.scope_id().with(("forma_phone_bar", icon)), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    solidcraft_ui_registry::publish_handle(&format!("phone:{icon}"), rect.center());
    let face = rect.shrink(t.space_4);
    if on {
        ui.painter().rect_filled(face, t.radius_md, t.app_bar_tab_active);
    } else if enabled && (response.hovered() || response.is_pointer_button_down_on()) {
        ui.painter().rect_filled(face, t.radius_md, t.app_bar_hover_button);
    }
    let opacity = if enabled { 1.0 } else { 0.4 };
    if icon == "menu" {
        let ink = t.app_bar_text.gamma_multiply(opacity);
        for dx in [-6.0, 0.0, 6.0] {
            ui.painter().circle_filled(rect.center() + vec2(dx, 0.0), 1.75, ink);
        }
    } else {
        crate::ui_kit::icons::paint_app_bar(ui.painter(), Rect::from_center_size(rect.center(), vec2(20.0, 20.0)), icon, opacity);
    }
    enabled && response.clicked()
}

/// The menu under the bar's last button.
fn menu(app: &mut SolveApp, ctx: &egui::Context, anchor: egui::Pos2) {
    let t = Tokens::get();
    let design = !app.home.open;
    let mut chosen: Option<&'static str> = None;
    let container = Container::new(ctx, Surface::Feature);
    let shown = container.area(Id::unique("forma_phone_menu")).movable(false).pivot(Align2::RIGHT_TOP).fixed_pos(anchor).order(egui::Order::Foreground).show(
        ctx,
        |ui| {
            Container::menu_frame().show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let width = 232.0;
                for &(id, label) in MENU {
                    if id.is_empty() {
                        let (line, _) = ui.allocate_exact_size(vec2(width, t.space_8), Sense::hover());
                        t.secondary_hline(ui.painter(), line.x_range(), line.center().y, t.dialog_rule);
                        continue;
                    }
                    if id == "download" && app.services.download_design.is_none() {
                        continue;
                    }
                    let text = match id {
                        // Offers the other workspace.
                        "workspace" => crate::toolbar::ribbon_label(app, if app.ui.architecture { "DESIGN" } else { "ARCHITECTURE" }),
                        "open" => format!("{}…", app.tr(label)),
                        "settings" => format!("{}…", app.tr(label)),
                        "new" | "save" => app.tr(label).to_string(),
                        _ => app.tr_label(label).to_string(),
                    };
                    let enabled = design || matches!(id, "new" | "open" | "settings");
                    let (row, response) = ui.allocate_exact_size(vec2(width, TARGET), if enabled { Sense::click() } else { Sense::hover() });
                    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &text));
                    solidcraft_ui_registry::publish_handle(&format!("phone:menu:{id}"), row.center());
                    if enabled && (response.hovered() || response.is_pointer_button_down_on()) {
                        ui.painter().rect_filled(row, t.radius_md, t.hover);
                    }
                    let ink = if enabled { t.form_ink } else { t.form_dim.gamma_multiply(0.6) };
                    crate::ui_kit::paint_text(ui, row.shrink2(vec2(t.space_12, 0.0)), &text, egui::FontId::proportional(t.font_label), ink, false);
                    if enabled && response.clicked() {
                        chosen = Some(id);
                    }
                }
            });
        },
    );
    // A press anywhere else closes it.
    let outside = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !shown.response.rect.contains(p)));
    if outside || chosen.is_some() {
        app.phone.menu = false;
    }
    match chosen {
        Some("workspace") => {
            let other = if app.ui.architecture { "design" } else { "architecture" };
            if let Err(error) = crate::workspace::enter(app, other) {
                app.set_status(error, true);
            }
        }
        Some(id) => crate::toolbar::run_file_row(app, id),
        None => {}
    }
}

/// The groups the dock shows now, and which of [`State::group`] remembers the choice among them.
fn groups(app: &SolveApp) -> (&'static [Group], usize) {
    if app.ui.tab == "SKETCH" {
        (SKETCH, 2)
    } else if app.ui.architecture {
        (ARCHITECTURE, 1)
    } else {
        (DESIGN, 0)
    }
}

/// The group for the selection, when it is all faces, all edges or all bodies.
fn context_group(app: &SolveApp) -> Option<Group> {
    use solidcraft_engine::Sel;
    let kind = |sel: &Sel| match sel {
        Sel::Face { .. } => Some(FACE),
        Sel::Edge { .. } => Some(EDGE),
        Sel::Body { .. } => Some(BODY),
        _ => None,
    };
    let mut kinds = app.session.selection.iter().map(kind);
    let first = kinds.next()??;
    kinds.all(|k| k.is_some_and(|k| k.0 == first.0)).then_some(first)
}

/// A group's name on its chip.
fn group_label(app: &SolveApp, name: &str) -> String {
    match name {
        "FACE" => app.tr_label("Face").to_string(),
        "EDGE" => app.tr_label("Edge").to_string(),
        "BODY" => app.tr_label("Body").to_string(),
        _ => crate::toolbar::ribbon_label(app, name),
    }
}

/// A command's name as the ribbon shows it.
fn command_label(app: &SolveApp, command: &solidcraft_engine::CommandSpec) -> String {
    let key = format!("cmd.{}", command.id);
    let named = app.tr(&key);
    if named == key { app.tr_label(command.label).to_string() } else { named.to_string() }
}

/// The dock at the bottom of the view, in place of the ribbon. Hidden while a command's sheet,
/// the items or the Personalize card are up: they stand where it does.
pub(crate) fn dock(app: &mut SolveApp, ui: &mut egui::Ui) {
    app.phone.dock = None;
    ui.ctx().data_mut(|d| d.remove::<Rect>(dock_id()));
    // The Personalize card stands there too while a make is being personalized.
    if app.phone.items || app.dialog.is_some() || crate::render_workspace::active(app) || crate::makes::personalizing(app) {
        return;
    }
    let t = Tokens::get();
    let ctx = ui.ctx().clone();
    let screen = ctx.content_rect();
    let gap = t.space_8;
    let full = (screen.width() - 2.0 * gap - 2.0 * t.space_4).max(TOOL.x);
    let (base, slot) = groups(app);
    let sketching = slot == 2;
    // What is selected brings its own group, first in the row and chosen when it appears.
    let context = context_group(app).filter(|_| !sketching);
    let named = context.map_or("", |group| group.0);
    if named != app.phone.context {
        app.phone.context = named;
        app.phone.context_on = context.is_some();
    }
    let sets: Vec<Group> = context.into_iter().chain(base.iter().copied()).collect();
    let offset = usize::from(context.is_some());
    let at = if context.is_some() && app.phone.context_on { 0 } else { (app.phone.group[slot] + offset).min(sets.len().saturating_sub(1)) };
    // The dock is as wide as what is in it, up to the screen: its groups (with Finish Sketch) or
    // the chosen group's tools, whichever is wider. It glides to its new width when the group or
    // the work changes; past the screen's width the rows scroll.
    let width = {
        let measure = |text: String, font: egui::FontId| ui.painter().layout_no_wrap(text, font, t.text).size().x;
        let chip = crate::ui_kit::type_face::semibold(t.font_small);
        let chips: f32 = sets.iter().map(|(name, _)| measure(group_label(app, name), chip.clone()) + 2.0 * t.space_12 + t.space_4).sum();
        let finish = sketching.then(|| solidcraft_engine::find_command("sketch.finish")).flatten();
        let finish = finish.map_or(0.0, |finish| measure(command_label(app, finish), chip.clone()) + 2.0 * t.space_16 + t.space_8);
        let tools: f32 = sets.get(at).map_or(&[][..], |group| group.1).iter().filter_map(|id| solidcraft_engine::find_command(id)).map(|c| tool_width(ui, app, c)).sum();
        let wanted = (chips + finish).max(tools).clamp((3.0 * TOOL.x).min(full), full);
        ctx.animate_value_with_time(Id::unique("forma_phone_dock_width"), wanted.ceil(), 0.16).min(full)
    };
    let mut start: Option<&'static str> = None;
    let mut choose: Option<usize> = None;
    let card = Container::navigation_card(&ctx, Id::unique("forma_phone_dock"), pos2(screen.center().x, screen.bottom() - gap), Align2::CENTER_BOTTOM, |ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing = vec2(0.0, t.space_4);
        // The groups, and while sketching the way out of the sketch at their end.
        let (row, _) = ui.allocate_exact_size(vec2(width, GROUPS_HEIGHT), Sense::hover());
        let finish = sketching.then(|| solidcraft_engine::find_command("sketch.finish")).flatten();
        let mut chips = row;
        if let Some(finish) = finish {
            let label = command_label(app, finish);
            let font = crate::ui_kit::type_face::semibold(t.font_small);
            let text_width = ui.painter().layout_no_wrap(label.clone(), font.clone(), t.on_accent).size().x;
            let button = Rect::from_min_max(pos2(row.right() - text_width - 2.0 * t.space_16, row.top() + t.space_2), pos2(row.right(), row.bottom() - t.space_2));
            let response = ui.interact(button, ui.scope_id().with("forma_phone_finish"), Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
            solidcraft_ui_registry::publish_handle("phone:finish", button.center());
            ui.painter().rect_filled(button, button.height() / 2.0, t.form_primary_fill);
            let ink = crate::ribbon::on_primary(&t);
            let galley = ui.painter().layout_no_wrap(label, font, ink);
            ui.painter().galley(button.center() - galley.size() / 2.0, galley, ink);
            if response.clicked() {
                start = Some("sketch.finish");
            }
            chips.max.x = button.left() - t.space_8;
        }
        let mut strip = ui.new_child(egui::UiBuilder::new().id_salt("forma_phone_groups").max_rect(chips));
        strip.set_clip_rect(strip.clip_rect().intersect(chips));
        egui::ScrollArea::horizontal().id_salt(("forma_phone_groups", slot)).auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(
            &mut strip,
            |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(t.space_4, 0.0);
                    for (index, (name, _)) in sets.iter().enumerate() {
                        let label = group_label(app, name);
                        let on = index == at;
                        let font = if on { crate::ui_kit::type_face::semibold(t.font_small) } else { crate::ui_kit::type_face::medium(t.font_small) };
                        let ink = if on { crate::ribbon::on_primary(&t) } else { t.text_dim };
                        let galley = ui.painter().layout_no_wrap(label.clone(), font, ink);
                        let (chip, response) = ui.allocate_exact_size(vec2(galley.size().x + 2.0 * t.space_12, GROUPS_HEIGHT - 2.0 * t.space_2), Sense::click());
                        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                        solidcraft_ui_registry::publish_handle(&format!("phone:group:{name}"), chip.center());
                        if on {
                            ui.painter().rect_filled(chip, chip.height() / 2.0, t.form_primary_fill);
                        } else if response.hovered() || response.is_pointer_button_down_on() {
                            ui.painter().rect_filled(chip, chip.height() / 2.0, t.hover);
                        }
                        ui.painter().galley(chip.center() - galley.size() / 2.0, galley, ink);
                        if response.clicked() {
                            choose = Some(index);
                        }
                    }
                });
            },
        );
        // The chosen group's tools.
        let (row, _) = ui.allocate_exact_size(vec2(width, TOOL.y), Sense::hover());
        let mut strip = ui.new_child(egui::UiBuilder::new().id_salt("forma_phone_tools").max_rect(row));
        strip.set_clip_rect(strip.clip_rect().intersect(row));
        egui::ScrollArea::horizontal().id_salt(("forma_phone_tools", slot, at)).auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(
            &mut strip,
            |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    for id in sets.get(at).map_or(&[][..], |group| group.1) {
                        let Some(command) = solidcraft_engine::find_command(id) else { continue };
                        if tool(ui, app, command) {
                            start = Some(command.id);
                        }
                    }
                });
            },
        );
    });
    app.phone.dock = Some(card.response.rect);
    ctx.data_mut(|d| d.insert_temp(dock_id(), card.response.rect));
    crate::shell::register_panel(app, "phone:dock", Some(card.response.rect));
    if let Some(index) = choose {
        app.phone.context_on = context.is_some() && index == 0;
        if !app.phone.context_on {
            app.phone.group[slot] = index.saturating_sub(offset);
        }
    }
    if let Some(id) = start {
        app.start(id);
    }
}

fn dock_id() -> Id {
    Id::unique("forma_phone_dock_rect")
}

/// `free` without the dock and the navigation bar that floats over it: where a message at the
/// bottom of the view may go on a phone. As given while the dock is not drawn.
pub(crate) fn above_dock(ctx: &egui::Context, mut free: Rect) -> Rect {
    if let Some(dock) = ctx.data(|d| d.get_temp::<Rect>(dock_id())) {
        let t = Tokens::get();
        let top = dock.top() - t.space_8 - (TARGET + t.space_8);
        free.max.y = free.max.y.min(top).max(free.min.y);
    }
    free
}

/// A tool's width in the dock: wide enough for its name's longest word, so the name wraps between
/// words and never inside one.
fn tool_width(ui: &egui::Ui, app: &SolveApp, command: &solidcraft_engine::CommandSpec) -> f32 {
    let t = Tokens::get();
    let font = egui::FontId::proportional(t.font_micro);
    let word = command_label(app, command).split_whitespace().map(|word| ui.painter().layout_no_wrap(word.to_owned(), font.clone(), t.text).size().x).fold(0.0, f32::max);
    (word + t.space_12).clamp(TOOL.x, TOOL.x * 1.5).ceil()
}

/// One tool in the dock: its icon over its name, on up to two lines.
fn tool(ui: &mut egui::Ui, app: &SolveApp, command: &'static solidcraft_engine::CommandSpec) -> bool {
    let t = Tokens::get();
    let label = command_label(app, command);
    let font = egui::FontId::proportional(t.font_micro);
    let (cell, response) = ui.allocate_exact_size(vec2(tool_width(ui, app, command), TOOL.y), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    solidcraft_ui_registry::publish_handle(&format!("phone:tool:{}", command.id), cell.center());
    if response.hovered() || response.is_pointer_button_down_on() {
        ui.painter().rect_filled(cell.shrink(t.space_2), t.radius_md, t.hover);
    }
    let icon = Rect::from_center_size(pos2(cell.center().x, cell.top() + t.space_8 + 12.0), vec2(24.0, 24.0));
    crate::icons::paint_icon(ui.painter(), icon, command.icon, 1.0);
    let mut job = egui::text::LayoutJob::simple(label, font, t.text, cell.width() - t.space_4);
    job.halign = egui::Align::Center;
    job.wrap.max_rows = 2;
    job.wrap.break_anywhere = false;
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(pos2(cell.center().x, icon.bottom() + t.space_2), galley, t.text);
    response.clicked()
}

/// The highest a command's sheet may reach: it stands on the bottom of the view (the kit's
/// `Panel::sheet`) and grows upward, leaving the top third of the view to the model.
pub(crate) fn sheet_top(_app: &SolveApp, content: Rect, bottom: f32) -> f32 {
    let gap = Tokens::get().space_8;
    (bottom - content.height() * 0.68).max(content.top() + gap)
}

/// The control channel's `ui.phone {on}`: the phone interface on or off whatever the window's
/// width, or back to following the width with `null`.
pub(crate) fn force(app: &mut SolveApp, on: Option<bool>) -> serde_json::Value {
    app.phone.forced = on;
    serde_json::json!({"forced": on, "on": app.phone.on, "max_width": MAX_WIDTH})
}
