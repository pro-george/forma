//! Forma: the assistant (`assistant`). A model answers through the host's `assistant_post`; here
//! a script stands in for it, so what is checked is Forma's side: what a request carries, how
//! tool calls are run and answered, what the person sees, and what a message costs to undo.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use solidcraft_ui_egui::assistant;
use solidcraft_ui_egui::scenario::Harness;

/// The requests the stand-in was sent, in order.
type Sent = Arc<Mutex<Vec<Value>>>;

/// A host whose model answers each request from `script`, given the request.
fn with_model(script: impl Fn(&Value) -> Value + Send + Sync + 'static) -> (Harness, Sent) {
    let mut h = Harness::new();
    let sent: Sent = Arc::default();
    let seen = sent.clone();
    h.app.services.assistant_post = Some(Arc::new(move |url: &str, body: Vec<u8>, done| {
        assert!(url.ends_with("/chat"), "{url}");
        let request: Value = serde_json::from_slice(&body).unwrap();
        let answer = script(&request);
        seen.lock().unwrap().push(request);
        let _ = done.send(Ok((200, json!({"choices": [{"message": answer}]}).to_string().into_bytes())));
    }));
    h.call("ui.assistant", json!({"url": "https://assistant.test"}));
    h.call("ui.home", json!({"open": false}));
    (h, sent)
}

fn tool_call(n: usize, name: &str, arguments: Value) -> Value {
    json!({"id": format!("call_{n}"), "type": "function", "function": {"name": name, "arguments": arguments.to_string()}})
}

fn calls(calls: Vec<Value>) -> Value {
    json!({"role": "assistant", "content": "", "tool_calls": calls, "reasoning": "kept to itself"})
}

/// Say something and let the conversation run to its end.
fn say(h: &mut Harness, text: &str) -> Value {
    h.call("ui.assistant", json!({"say": text}));
    for _ in 0..60 {
        h.frames(1);
        let state = h.call("ui.assistant", json!({}));
        if state["result"]["waiting"] == false {
            return state["result"].clone();
        }
    }
    panic!("the assistant never finished");
}

fn last_role(request: &Value) -> &str {
    request["messages"].as_array().and_then(|m| m.last()).and_then(|m| m["role"].as_str()).unwrap_or("")
}

fn box_script() -> Value {
    json!([
        {"command": "parameters.change", "params": {"name": "Width", "expression": "60 mm", "comment": "Width", "favorite": true}},
        {"command": "sketch.create", "params": {"plane": "XY", "name": "Base"}},
        {"command": "sketch.rectangle.two_point", "params": {"p0": [0, 0], "p1": ["Width", 40]}},
        {"command": "sketch.finish", "params": {}},
        {"command": "solid.extrude", "params": {"distance": "20 mm", "body_name": "Block"}}
    ])
}

/// Nothing of the assistant shows, and nothing is asked, while there is no address.
#[test]
fn without_an_address_there_is_no_assistant() {
    let mut h = Harness::new();
    h.app.services.assistant_post = Some(Arc::new(|_: &str, _: Vec<u8>, _| panic!("nothing may be sent")));
    h.call("ui.assistant", json!({"url": ""}));
    h.call("ui.home", json!({"open": false}));
    h.frames(2);
    let state = h.call("ui.assistant", json!({"open": true}));
    assert_eq!(state["result"]["available"], false);
    let handles = h.call("ui.handles", json!({"prefix": "assistant:"}));
    assert_eq!(handles["result"].as_array().map(Vec::len), Some(0), "{handles}");
}

/// A request carries the guide, the four tools and the person's words with the design as it
/// stands; a `run` builds the design, tells the model how it stands for printing, and the whole
/// message is one step to undo.
#[test]
fn a_message_builds_the_design_in_one_undo_step() {
    let (mut h, sent) = with_model(|request| match last_role(request) {
        "user" => calls(vec![tool_call(1, "run", json!({"commands": box_script()}))]),
        _ => json!({"role": "assistant", "content": "A 60 × 40 × 20 mm block. Change Width to resize it."}),
    });
    let before = h.call("ui.assistant", json!({}))["result"]["undo"].as_u64().unwrap();
    let state = say(&mut h, "a small block");
    let sent = sent.lock().unwrap();
    assert_eq!(sent.len(), 2, "one round of tools, one answer");
    let first = &sent[0];
    assert_eq!(first["messages"][0]["role"], "system");
    assert!(first["messages"][0]["content"].as_str().unwrap().contains("parametric 3D modeller"));
    let names: Vec<&str> = first["tools"].as_array().unwrap().iter().filter_map(|t| t["function"]["name"].as_str()).collect();
    assert_eq!(names, ["run", "look", "find", "describe"]);
    let asked = first["messages"][1]["content"].as_str().unwrap();
    assert!(asked.starts_with("a small block") && asked.contains("[The design now:"), "{asked}");
    // The tool's answer: every step done, and the design with its print check.
    let told: Value = serde_json::from_str(sent[1]["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap()).unwrap();
    assert_eq!(told["done"].as_array().map(Vec::len), Some(5), "{told}");
    assert!(told["failed"].is_null());
    assert_eq!(told["design"]["bodies"][0]["name"], "Block");
    assert_eq!(told["design"]["bodies"][0]["size_mm"], json!([60.0, 40.0, 20.0]));
    assert_eq!(told["design"]["print"]["verdict"], "ready");
    // The model's own fields are not sent back to it.
    assert!(sent[1]["messages"][2].get("reasoning").is_none());
    // What the person sees: their words, five steps, the answer.
    let items = state["items"].as_array().unwrap();
    assert_eq!(items.len(), 7, "{items:?}");
    assert_eq!(items[0]["you"], "a small block");
    assert!(items[1..6].iter().all(|item| item["ok"] == true));
    assert!(items[6]["forma"].as_str().unwrap().starts_with("A 60"));
    assert_eq!(state["undo"].as_u64().unwrap(), before + 1, "the message is one step back");
    drop(sent);
    h.call("engine.execute", json!({"command": "edit.undo"}));
    let check = h.call("ui.print_check", json!({}));
    assert!(check["result"]["report"].is_null(), "one undo takes the whole block away: {check}");
}

/// A step that fails stops the run there: the model is told which and why, the steps before it
/// stay, and the person sees the failed step.
#[test]
fn a_failed_step_is_told_and_mended() {
    let (mut h, sent) = with_model(|request| {
        let tools_so_far = request["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "tool").count();
        match tools_so_far {
            0 => calls(vec![tool_call(
                1,
                "run",
                json!({"commands": [
                    {"command": "solid.box", "params": {"length": "30 mm", "width": "20 mm", "height": "10 mm", "body_name": "Block"}},
                    {"command": "solid.filet", "params": {"edges": [[0, 0, 5]], "radius": "2 mm"}},
                    {"command": "solid.chamfer", "params": {"edges": [[15, 0, 10]], "distance": "1 mm"}}
                ]}),
            )]),
            1 => calls(vec![tool_call(2, "find", json!({"query": "fillet round edges"})), tool_call(3, "describe", json!({"commands": ["solid.fillet", "file.save"]}))]),
            2 | 3 => calls(vec![tool_call(4, "run", json!({"commands": [{"command": "solid.fillet", "params": {"edges": [[0, 0, 5]], "radius": "2 mm"}}]}))]),
            _ => json!({"role": "assistant", "content": "Rounded."}),
        }
    });
    let state = say(&mut h, "a block with a rounded edge");
    let sent = sent.lock().unwrap();
    let tool_answers: Vec<Value> = sent
        .last()
        .unwrap()["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["role"] == "tool")
        .map(|m| serde_json::from_str(m["content"].as_str().unwrap()).unwrap())
        .collect();
    assert_eq!(tool_answers[0]["failed"]["step"], 2, "{}", tool_answers[0]);
    assert_eq!(tool_answers[0]["done"].as_array().map(Vec::len), Some(1));
    assert_eq!(tool_answers[0]["not_run"], 1);
    assert_eq!(tool_answers[0]["design"]["bodies"][0]["name"], "Block", "the box before the failure stays");
    assert!(tool_answers[1]["found"].as_array().unwrap().iter().any(|hit| hit["command"] == "solid.fillet"), "{}", tool_answers[1]);
    assert!(tool_answers[2]["commands"][0]["parameters"].as_str().unwrap().contains("radius"));
    assert!(tool_answers[2]["commands"][1]["error"].is_string(), "a file command is not in its catalogue");
    assert!(tool_answers[3]["failed"].is_null(), "{}", tool_answers[3]);
    let steps: Vec<bool> = state["items"].as_array().unwrap().iter().filter_map(|item| item["ok"].as_bool()).collect();
    assert_eq!(steps, [true, false, true]);
}

/// Files, preferences and the program are never the model's, however it asks.
#[test]
fn commands_outside_the_design_are_refused() {
    let (mut h, sent) = with_model(|request| match last_role(request) {
        "user" => calls(vec![tool_call(
            1,
            "run",
            json!({"commands": [{"command": "file.save_mesh", "params": {"path": "/tmp/forma-assistant-must-not-write.stl", "format": "stl"}}]}),
        )]),
        _ => json!({"role": "assistant", "content": "Press Get the print file."}),
    });
    let state = say(&mut h, "save it for me");
    let sent = sent.lock().unwrap();
    let told: Value = serde_json::from_str(sent[1]["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap()).unwrap();
    assert!(told["failed"]["error"].as_str().unwrap().contains("not the assistant's"), "{told}");
    assert!(!std::path::Path::new("/tmp/forma-assistant-must-not-write.stl").exists());
    assert_eq!(state["items"][1]["ok"], false);
    for id in ["prefs.set", "app.quit", "plugin.run", "doc.open", "view.fit", "render.start"] {
        let mut probe = Harness::new();
        probe.call("ui.home", json!({"open": false}));
        assert!(!assistant::would_run(&mut probe.app, id), "{id}");
    }
    let mut probe = Harness::new();
    assert!(assistant::would_run(&mut probe.app, "solid.extrude") && assistant::would_run(&mut probe.app, "parameters.change"));
}

/// A model that never stops calling tools is stopped, and the next message still goes through.
#[test]
fn a_message_that_never_ends_is_stopped() {
    let (mut h, sent) = with_model(|request| {
        let said = request["messages"].as_array().unwrap().iter().rev().find(|m| m["role"] == "user").unwrap()["content"].as_str().unwrap().to_string();
        if said.starts_with("hello") { json!({"role": "assistant", "content": "Hello."}) } else { calls(vec![tool_call(1, "look", json!({}))]) }
    });
    let state = say(&mut h, "go round");
    assert!(state["items"].as_array().unwrap().last().unwrap()["problem"].is_string(), "{state}");
    let rounds = sent.lock().unwrap().len();
    assert!((10..=20).contains(&rounds), "{rounds}");
    let state = say(&mut h, "hello again");
    assert_eq!(state["items"].as_array().unwrap().last().unwrap()["forma"], "Hello.");
    // Every tool answer in a request follows the call that asked for it.
    let sent = sent.lock().unwrap();
    let messages = sent.last().unwrap()["messages"].as_array().unwrap();
    for (index, message) in messages.iter().enumerate().filter(|(_, m)| m["role"] == "tool") {
        let asked = messages[..index].iter().rev().find(|m| m["role"] == "assistant").unwrap();
        assert!(asked["tool_calls"].as_array().unwrap().iter().any(|call| call["id"] == message["tool_call_id"]), "{message}");
    }
}

/// What the service says when it fails is said to the person, and nothing is left half-sent.
#[test]
fn a_refusal_from_the_service_is_said() {
    let mut h = Harness::new();
    h.app.services.assistant_post = Some(Arc::new(|_: &str, _: Vec<u8>, done| {
        let _ = done.send(Ok((429, json!({"error": {"message": "Rate limit reached"}}).to_string().into_bytes())));
    }));
    h.call("ui.assistant", json!({"url": "https://assistant.test"}));
    h.call("ui.home", json!({"open": false}));
    let state = say(&mut h, "a cube");
    assert!(state["items"][1]["problem"].as_str().unwrap().contains("busy"), "{state}");
    h.app.services.assistant_post = Some(Arc::new(|_: &str, _: Vec<u8>, done| {
        let _ = done.send(Err("offline".into()));
    }));
    let state = say(&mut h, "a cube");
    assert!(state["items"].as_array().unwrap().last().unwrap()["problem"].as_str().unwrap().contains("offline"), "{state}");
}

/// A refusal for the minute's limit is waited out and asked again; a day's limit is said.
#[test]
fn a_limit_for_the_minute_is_waited_out() {
    let mut h = Harness::new();
    let asked = Arc::new(Mutex::new(0usize));
    let count = asked.clone();
    h.app.services.assistant_post = Some(Arc::new(move |_: &str, _: Vec<u8>, done| {
        let mut n = count.lock().unwrap();
        *n += 1;
        let answer = if *n == 1 {
            (429, json!({"error": {"message": "Rate limit reached on tokens per minute (TPM): Limit 8000, Used 6943, Requested 4441. Please try again in 50ms. Need more tokens?"}}))
        } else {
            (200, json!({"choices": [{"message": {"role": "assistant", "content": "Here it is."}}]}))
        };
        let _ = done.send(Ok((answer.0, answer.1.to_string().into_bytes())));
    }));
    h.call("ui.assistant", json!({"url": "https://assistant.test"}));
    h.call("ui.home", json!({"open": false}));
    h.call("ui.assistant", json!({"say": "a cube"}));
    h.frames(1);
    let held = h.call("ui.assistant", json!({}));
    assert_eq!(held["result"]["holding"], true, "{held}");
    assert_eq!(held["result"]["waiting"], true, "{held}");
    let mut state = Value::Null;
    for _ in 0..200 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.frames(1);
        state = h.call("ui.assistant", json!({}))["result"].clone();
        if state["waiting"] == false {
            break;
        }
    }
    assert_eq!(state["items"].as_array().unwrap().last().unwrap()["forma"], "Here it is.", "{state}");
    assert_eq!(*asked.lock().unwrap(), 2);

    // A message that is waiting its turn stops at once, and the next one is answered.
    *asked.lock().unwrap() = 0;
    h.call("ui.assistant", json!({"say": "another"}));
    h.frames(1);
    let stopped = h.call("ui.assistant", json!({"stop": true}));
    assert_eq!(stopped["result"]["waiting"], false, "{stopped}");
    let state = say(&mut h, "and another");
    assert_eq!(state["items"].as_array().unwrap().last().unwrap()["forma"], "Here it is.", "{state}");

    h.app.services.assistant_post = Some(Arc::new(|_: &str, _: Vec<u8>, done| {
        let said = "Rate limit reached on tokens per day (TPD): Limit 200000, Used 199000, Requested 4441. Please try again in 31m2.5s.";
        let _ = done.send(Ok((429, json!({"error": {"message": said}}).to_string().into_bytes())));
    }));
    let state = say(&mut h, "one more");
    assert!(state["items"].as_array().unwrap().last().unwrap()["problem"].as_str().unwrap().contains("today"), "{state}");
}

/// The chat is drawn: a button on a desktop, a button in the bar on a phone, the conversation
/// and its field once open.
#[test]
fn the_chat_is_drawn_on_a_desktop_and_on_a_phone() {
    let (mut h, _sent) = with_model(|_| json!({"role": "assistant", "content": "Hello."}));
    let handles = |h: &mut Harness, prefix: &str| -> Vec<String> {
        h.call("ui.handles", json!({"prefix": prefix}))["result"].as_array().map(|l| l.iter().filter_map(|v| v["name"].as_str().map(str::to_owned)).collect()).unwrap_or_default()
    };
    h.frames(3);
    assert_eq!(handles(&mut h, "assistant:"), ["assistant:open"]);
    say(&mut h, "hello");
    h.frames(2);
    let shown = handles(&mut h, "assistant:");
    for name in ["assistant:field", "assistant:send", "assistant:close", "assistant:new", "assistant:item:0:you", "assistant:item:1:forma"] {
        assert!(shown.iter().any(|h| h == name), "{name} in {shown:?}");
    }
    h.call("ui.assistant", json!({"open": false}));
    h.call("ui.phone", json!({"on": true}));
    h.frames(3);
    assert_eq!(handles(&mut h, "phone:assistant").len(), 1, "the phone's bar has the button");
    assert!(handles(&mut h, "assistant:").is_empty(), "and no floating one");
    h.call("ui.assistant", json!({"open": true}));
    h.frames(3);
    assert!(handles(&mut h, "assistant:field").len() == 1);
    assert!(handles(&mut h, "print:check").is_empty(), "the chat has the top of a phone's view");
    h.call("ui.phone", json!({"on": false}));
}
