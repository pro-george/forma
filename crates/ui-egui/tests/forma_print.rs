//! Forma: printing first. The print check (`print_check`) reads a design the way a printer
//! will meet it; the makes (`makes`) are ready designs opened from the start page with a
//! Personalize card. The readings are checked on plain meshes; the makes and the card through
//! the control channel, as a person's presses arrive.

use serde_json::json;
use solidcraft_engine::geom::Mesh;
use solidcraft_ui_egui::makes::makes;
use solidcraft_ui_egui::print_check::{Verdict, measure};
use solidcraft_ui_egui::scenario::Harness;

fn handles(h: &mut Harness, prefix: &str) -> Vec<String> {
    let reply = h.call("ui.handles", json!({"prefix": prefix}));
    reply["result"].as_array().map(|list| list.iter().filter_map(|v| v["name"].as_str().map(str::to_owned)).collect()).unwrap_or_default()
}


/// A box from `lo` to `hi`, its faces looking outward.
fn block(lo: [f64; 3], hi: [f64; 3]) -> Mesh {
    let p = |x: usize, y: usize, z: usize| solidcore_record::Vec3::new([lo[0], hi[0]][x], [lo[1], hi[1]][y], [lo[2], hi[2]][z]);
    let positions = vec![p(0, 0, 0), p(1, 0, 0), p(1, 1, 0), p(0, 1, 0), p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1)];
    let triangles =
        vec![[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]];
    Mesh { positions, triangles, ..Default::default() }
}

#[test]
fn a_block_on_the_plate_is_ready_and_a_table_needs_supports() {
    let plate = [256.0; 3];
    let block_only = measure([&block([0.0; 3], [40.0, 30.0, 10.0])], plate).unwrap();
    assert_eq!(block_only.size, [40.0, 30.0, 10.0]);
    assert!((block_only.contact - 1200.0).abs() < 1e-6 && block_only.overhang == 0.0);
    assert_eq!(block_only.verdict(), Verdict::Ready);
    // A leg with a wide top on it: the top's underside hangs in the air, less where the leg is
    // (two meshes, so the leg's top is not taken away: the top's whole underside counts).
    let (leg, top) = (block([0.0; 3], [10.0, 10.0, 20.0]), block([-20.0, -20.0, 20.0], [30.0, 30.0, 24.0]));
    let table = measure([&leg, &top], plate).unwrap();
    assert!((table.contact - 100.0).abs() < 1e-6);
    assert!((table.overhang - 2500.0).abs() < 1e-6);
    assert_eq!(table.verdict(), Verdict::Supports);
}

#[test]
fn the_plate_is_tried_both_ways_round_and_its_height_counts() {
    let long = block([0.0; 3], [200.0, 100.0, 10.0]);
    assert!(measure([&long], [120.0, 220.0, 100.0]).unwrap().fits(), "turned a quarter it fits");
    let over = measure([&long], [180.0, 180.0, 180.0]).unwrap();
    assert_eq!(over.verdict(), Verdict::TooBig);
    assert!((over.over() - 20.0).abs() < 1e-9);
    assert_eq!(measure([&long], [256.0, 256.0, 5.0]).unwrap().verdict(), Verdict::TooBig);
}

#[test]
fn a_ball_touching_the_plate_at_a_point_is_not_flat() {
    // Two faces meeting the plate along an edge only: a wedge on its edge.
    let v = |x: f64, y: f64, z: f64| solidcore_record::Vec3::new(x, y, z);
    let wedge = Mesh {
        positions: vec![v(0.0, 0.0, 0.0), v(0.0, 20.0, 0.0), v(-10.0, 0.0, 30.0), v(-10.0, 20.0, 30.0), v(10.0, 0.0, 30.0), v(10.0, 20.0, 30.0)],
        triangles: vec![[0, 1, 3], [0, 3, 2], [0, 4, 5], [0, 5, 1], [2, 3, 5], [2, 5, 4], [0, 2, 4], [1, 5, 3]],
        ..Default::default()
    };
    let report = measure([&wedge], [256.0; 3]).unwrap();
    assert_eq!(report.contact, 0.0);
    assert_eq!(report.verdict(), Verdict::NotFlat);
}

/// Every make builds from its script, stands ready to print as it opens, and every control of
/// its card is a favourite parameter of the design, inside the range the card gives it.
#[test]
fn every_make_builds_ready_to_print_with_its_controls() {
    for make in makes() {
        let mut h = Harness::new();
        let opened = h.call("ui.make", json!({"open": make.id}));
        assert_eq!(opened["ok"], true, "{}: {opened}", make.id);
        h.frames(3);
        let state = &opened["result"];
        assert_eq!(state["active"], make.id);
        assert_eq!(state["card"], true);
        let controls = state["controls"].as_array().unwrap();
        assert_eq!(controls.len(), make.controls.len(), "{}: {controls:?}", make.id);
        for (control, range) in controls.iter().zip(make.controls) {
            assert_eq!(control["name"], range.param, "{}: the card keeps the make's order", make.id);
            if range.max > range.min {
                let value = control["value"].as_f64().unwrap();
                assert!((range.min..=range.max).contains(&value), "{} {}: {value}", make.id, range.param);
            }
        }
        let check = h.call("ui.print_check", json!({}));
        assert_eq!(check["result"]["verdict"], "ready", "{}: {check}", make.id);
        assert!(!handles(&mut h, "make:control:").is_empty(), "{}: the card is drawn", make.id);
        assert!(handles(&mut h, "print:check").len() == 1, "{}: with the print check on it", make.id);
    }
}

/// The ends of every number control build, and are still ready to print.
#[test]
fn every_control_builds_at_both_ends() {
    for make in makes() {
        let mut h = Harness::new();
        h.call("ui.make", json!({"open": make.id}));
        for range in make.controls.iter().filter(|c| c.max > c.min) {
            for end in [range.min, range.max] {
                let set = h.call("ui.make", json!({"set": {range.param: end}}));
                assert_eq!(set["ok"], true, "{} {}={end}: {set}", make.id, range.param);
                assert!(set["result"]["error"].is_null(), "{} {}={end}: {set}", make.id, range.param);
            }
            // Back near the middle before the next control is tried.
            h.call("ui.make", json!({"set": {range.param: (range.min + range.max) / 2.0}}));
        }
        let check = h.call("ui.print_check", json!({}));
        assert_ne!(check["result"]["verdict"], "too_big", "{}: {check}", make.id);
    }
}

/// The card's changes reach the design, a control's changes one after another are one step to
/// undo, and the name tag's words follow its text control.
#[test]
fn the_card_changes_the_design_and_a_drag_is_one_undo() {
    let mut h = Harness::new();
    h.call("ui.make", json!({"open": "nametag"}));
    let size = |h: &mut Harness| h.call("ui.print_check", json!({}))["result"]["report"]["size"].clone();
    let before = size(&mut h);
    for length in [70.0, 80.0, 90.0] {
        h.call("ui.make", json!({"set": {"Length": length}}));
    }
    let long = size(&mut h);
    assert!((long[0].as_f64().unwrap() - 90.0).abs() < 0.2, "{long}");
    let named = h.call("ui.make", json!({"set": {"Name": "Ana"}}));
    assert_eq!(named["result"]["controls"][0]["value"], "Ana", "{named}");
    // One step back takes the name back, the next the whole run of lengths.
    h.call("engine.execute", json!({"command": "edit.undo"}));
    h.call("engine.execute", json!({"command": "edit.undo"}));
    assert_eq!(size(&mut h), before);
}

/// The print file is a 3MF with each visible body an object of its own.
#[test]
fn the_print_file_holds_each_body_as_an_object() {
    let mut h = Harness::new();
    h.call("ui.make", json!({"open": "box"}));
    let path = std::env::temp_dir().join(format!("forma-print-{}.3mf", std::process::id()));
    let printed = h.call("ui.make", json!({"print": path.to_string_lossy()}));
    assert_eq!(printed["result"]["printed"], 2, "the box and its lid: {printed}");
    let bytes = std::fs::read(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(bytes.get(..2), Some(&b"PK"[..]), "a 3MF is a zip package");
    assert!(bytes.len() > 2000);
}

/// On a phone the card stands where the dock does, and putting it away brings the dock back
/// with a way to the card on the print check's pill.
#[test]
fn on_a_phone_the_card_takes_the_docks_place() {
    let mut h = Harness::new();
    h.call("ui.phone", json!({"on": true}));
    h.call("ui.make", json!({"open": "stand"}));
    h.frames(3);
    assert!(handles(&mut h, "phone:tool:").is_empty(), "the dock makes room for the card");
    assert!(!handles(&mut h, "make:control:").is_empty());
    h.call("ui.make", json!({"card": false}));
    h.frames(3);
    assert!(!handles(&mut h, "phone:tool:").is_empty(), "the dock is back");
    assert!(handles(&mut h, "make:control:").is_empty());
    assert_eq!(handles(&mut h, "print:personalize").len(), 1, "and the pill leads back to the card");
    h.call("ui.phone", json!({"on": false}));
}

/// The overhangs are painted only while the check's card is open or a make is being
/// personalized, and only when something does hang in the air.
#[test]
fn a_table_is_told_it_needs_supports() {
    let mut h = Harness::new();
    h.call("ui.home", json!({"open": false}));
    h.call("engine.execute", json!({"command": "solid.box", "params": {"length": 10, "width": 10, "height": 20}}));
    h.call("engine.execute", json!({"command": "solid.box", "params": {"length": 50, "width": 50, "height": 4, "corner": [-20, -20, 20], "operation": "join"}}));
    h.frames(3);
    let check = h.call("ui.print_check", json!({"open": true}));
    assert_eq!(check["result"]["verdict"], "supports", "{check}");
    let hang = check["result"]["report"]["overhang"].as_f64().unwrap();
    assert!((hang - 2400.0).abs() < 1.0, "the top's underside less the leg: {hang}");
    h.frames(2);
    assert_eq!(handles(&mut h, "print:row:overhangs").len(), 1, "the open card says so in a row");
    // A plate too small for it comes first.
    let small = h.call("ui.print_check", json!({"plate": [40, 40, 40]}));
    assert_eq!(small["result"]["verdict"], "too_big", "{small}");
    h.call("ui.print_check", json!({"plate": [256, 256, 256], "open": false}));
}
