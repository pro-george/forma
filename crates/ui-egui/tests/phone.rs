//! Forma: the phone interface (`phone`). A narrow window gets its own bar, a tool dock in the
//! ribbon's place and finger-sized controls; a wide one keeps the desktop interface. Driven
//! through the control channel, as a person's taps arrive.

use serde_json::json;
use solidcraft_ui_egui::scenario::Harness;

/// The names of the handles drawn last frame under `prefix`.
fn handles(h: &mut Harness, prefix: &str) -> Vec<String> {
    let reply = h.call("ui.handles", json!({"prefix": prefix}));
    reply["result"].as_array().map(|list| list.iter().filter_map(|v| v["name"].as_str().map(str::to_owned)).collect()).unwrap_or_default()
}

fn design() -> Harness {
    let mut h = Harness::new();
    h.call("ui.home", json!({"open": false}));
    h.call("engine.execute", json!({"command": "solid.box", "params": {"length": 40, "width": 30, "height": 20}}));
    h.frames(3);
    h
}

#[test]
fn a_phone_gets_its_own_bar_and_a_dock_in_place_of_the_ribbon() {
    let mut h = design();
    assert!(handles(&mut h, "phone:").is_empty(), "a wide window keeps the desktop interface");
    assert!(!handles(&mut h, "toolbar:").is_empty(), "and its ribbon");
    let desktop = solidcraft_theme::Tokens::get().control_height;

    assert_eq!(h.call("ui.phone", json!({"on": true}))["ok"], true);
    h.frames(3);
    let phone = handles(&mut h, "phone:");
    for name in ["phone:home", "phone:undo", "phone:redo", "phone:folder", "phone:menu", "phone:group:CREATE", "phone:group:MODIFY", "phone:tool:solid.extrude"] {
        assert!(phone.iter().any(|n| n == name), "{name} is drawn: {phone:?}");
    }
    assert!(handles(&mut h, "toolbar:").is_empty(), "a phone has no ribbon");
    // Every tool the dock draws starts a real command.
    let tools: Vec<&str> = phone.iter().filter_map(|n| n.strip_prefix("phone:tool:")).collect();
    assert!(tools.len() >= 5, "{tools:?}");
    for id in tools {
        assert!(solidcraft_engine::find_command(id).is_some(), "{id}");
    }
    // Controls are finger-sized, and a pill stays a pill.
    let t = solidcraft_theme::Tokens::get();
    assert_eq!(t.control_height, 40.0);
    assert!(f32::from(t.control_radius) <= t.control_height / 2.0);
    assert!(t.form_card_width >= 288.0);

    // A command's sheet stands where the dock was.
    let started = h.call("ui.start", json!({"command": "solid.fillet"}));
    assert_eq!(started["result"]["dialog"]["command"], "solid.fillet", "{started}");
    h.frames(3);
    assert!(handles(&mut h, "phone:tool:").is_empty(), "the dock makes room for the sheet");
    assert!(handles(&mut h, "phone:menu").len() == 1, "the bar stays");

    // Back on a wide window the desktop interface and its dimensions return.
    h.call("ui.phone", json!({"on": false}));
    h.frames(3);
    assert!(handles(&mut h, "phone:").is_empty());
    assert!(!handles(&mut h, "toolbar:").is_empty());
    assert_eq!(solidcraft_theme::Tokens::get().control_height, desktop);
}

#[test]
fn the_dock_follows_the_workspace() {
    let mut h = design();
    h.call("ui.phone", json!({"on": true}));
    assert_eq!(h.call("ui.workspace", json!({"workspace": "architecture"}))["ok"], true);
    h.frames(3);
    let phone = handles(&mut h, "phone:");
    for name in ["phone:group:PLAN", "phone:group:STRUCTURE", "phone:group:OPENINGS", "phone:group:PRINT", "phone:tool:arch.level"] {
        assert!(phone.iter().any(|n| n == name), "{name} is drawn: {phone:?}");
    }
    assert!(!phone.iter().any(|n| n == "phone:tool:solid.extrude"), "the design's tools are the Design workspace's");
}
