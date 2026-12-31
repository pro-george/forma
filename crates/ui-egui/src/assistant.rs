//! Forma: the assistant. A person says what they want; a model hosted by Groq builds it in the
//! open design through Forma's own commands. It runs wherever Forma does, the browser and the
//! phone included: the conversation goes to Forma's proxy (`deploy/assistant-proxy`), which
//! holds the Groq key and chooses the model, so no key ever reaches this program.
//!
//! What the model knows about Forma it is told with every request: the modelling guide
//! (`crates/ui-egui/assistant/guide.md`, every example in it a script that ran), four tools, and
//! after each step the design as it now stands with its print check.
//!
//! - `run`: commands in order, through the same path as the control channel's `engine.execute`,
//!   each passed by the agent chat's gate first: files, preferences and the interface are never
//!   the model's.
//! - `look`: the design (bodies with their sizes, parameters, sketches, features, print check).
//! - `find`, `describe`: Forma's command catalogue, searched and read, for what the guide lacks.
//!
//! Everything one message changes is one step to undo. Nothing here is shown until an address
//! is set: [`ASSISTANT_URL`], or `ui.assistant {url}` on the control channel for looking at it.

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};

use egui::{Align2, Rect, Sense, pos2, vec2};
use serde_json::{Value, json};
use solidcraft_theme::Tokens;

use crate::SolveApp;

/// The proxy's address, with no slash at the end: Forma posts to it plus `/chat`. It is the PHP
/// proxy on Pro Creative's hosting (`deploy/assistant-proxy/cpanel`). Empty: no assistant.
pub const ASSISTANT_URL: &str = "https://procreative.ro/forma-assistant/index.php";

/// The model's instructions.
const GUIDE: &str = include_str!("../assistant/guide.md");
/// Requests one message may take: each is an answer or a round of tool calls.
const MAX_ROUNDS: usize = 14;
/// Times one message waits out the service's limit, and the longest single wait, in seconds.
const MAX_HOLDS: usize = 8;
const MAX_HOLD: f64 = 70.0;
/// Commands one `run` may hold.
const MAX_COMMANDS: usize = 60;
/// Characters of conversation sent with a request; older messages are dropped whole.
const MAX_HISTORY: usize = 90_000;
/// Longest tool result handed back to the model.
const MAX_RESULT: usize = 12_000;
/// Longest message a person may send.
const MAX_MESSAGE: usize = 4_000;

/// What the host answers a request with: the status and the body, or why it failed.
pub type Reply = Result<(u16, Vec<u8>), String>;
/// The host's way to send JSON to an address and answer on the channel later (the browser has
/// no call that waits).
pub type Post = Arc<dyn Fn(&str, Vec<u8>, Sender<Reply>) + Send + Sync>;

/// A line of the conversation as the person sees it.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    You(String),
    Forma(String),
    /// A command the assistant ran, or tried to.
    Step { text: String, ok: bool },
    /// What went wrong outside the design: the network, the service, a limit.
    Problem(String),
}

pub struct State {
    /// The chat is shown.
    pub open: bool,
    /// An address set while running (the control channel, `FORMA_ASSISTANT_URL`), over the built-in one.
    url: Option<String>,
    draft: String,
    /// The words typed into the start page's box.
    pub(crate) home_draft: String,
    items: Vec<Item>,
    /// The conversation as the model gets it, without the guide.
    messages: Vec<Value>,
    tx: Sender<Reply>,
    rx: Mutex<Receiver<Reply>>,
    /// A request is out.
    waiting: bool,
    /// Requests this message has taken.
    rounds: usize,
    /// The service asked to wait its limit out: when to ask again. The message is still being
    /// answered, with no request out.
    again: Option<web_time::Instant>,
    /// Times this message has waited so.
    holds: usize,
    /// The undo depth before this message's first change.
    undo_at: Option<usize>,
    /// This message ran a command: the design is framed again when it is answered.
    changed: bool,
    /// Answers still to throw away: requests that were out when the person pressed Stop.
    stale: usize,
    /// Forma's commands (id, label, parameters), read once.
    catalogue: Vec<(String, String, String)>,
    /// Where the chat stood last frame: it covers the view there.
    pub(crate) rect: Option<Rect>,
    /// The conversation grew: show its end.
    to_end: bool,
}

impl Default for State {
    fn default() -> Self {
        let (tx, rx) = channel();
        State {
            open: false,
            url: std::env::var("FORMA_ASSISTANT_URL").ok().filter(|u| !u.trim().is_empty()),
            draft: String::new(),
            home_draft: String::new(),
            items: Vec::new(),
            messages: Vec::new(),
            tx,
            rx: Mutex::new(rx),
            waiting: false,
            rounds: 0,
            again: None,
            holds: 0,
            undo_at: None,
            changed: false,
            stale: 0,
            catalogue: Vec::new(),
            rect: None,
            to_end: false,
        }
    }
}

fn address(app: &SolveApp) -> Option<String> {
    let url = app.assistant.url.as_deref().unwrap_or(ASSISTANT_URL).trim().trim_end_matches('/');
    (!url.is_empty()).then(|| url.to_string())
}

/// Whether Forma has an assistant here: an address to ask and a host that can ask it.
pub fn available(app: &SolveApp) -> bool {
    address(app).is_some() && app.services.assistant_post.is_some()
}

/// The tools the model is offered.
fn tools() -> Value {
    let tool = |name: &str, description: &str, parameters: Value| json!({"type": "function", "function": {"name": name, "description": description, "parameters": parameters}});
    json!([
        tool(
            "run",
            "Run Forma commands in order on the open design. Stops at the first command that fails: the ones before it stay done. Answers with what each made, the failure if there was one, and the design as it now stands with its print check.",
            json!({"type": "object", "required": ["commands"], "properties": {"commands": {"type": "array", "items": {"type": "object", "required": ["command"], "properties": {
                "command": {"type": "string", "description": "A command id, such as sketch.create or solid.extrude"},
                "params": {"type": "object", "description": "The command's parameters"}
            }}}}}),
        ),
        tool("look", "The open design: bodies with their sizes and places, parameters, sketches, features with their errors, and how it stands for printing.", json!({"type": "object", "properties": {}})),
        tool(
            "find",
            "Search Forma's commands by what they do. Answers with matching command ids and a line on each; read one with `describe` before using it.",
            json!({"type": "object", "required": ["query"], "properties": {"query": {"type": "string", "description": "A few words: thread, circular pattern, loft, text on a curve"}}}),
        ),
        tool(
            "describe",
            "The exact parameters of up to four commands, by id.",
            json!({"type": "object", "required": ["commands"], "properties": {"commands": {"type": "array", "items": {"type": "string"}}}}),
        ),
    ])
}

/// A size in mm to a hundredth.
fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// The design in a few lines, for the model: what a person would see at a glance.
fn brief(app: &mut SolveApp) -> Value {
    let inspect = app.session.execute("document.inspect", &json!({})).unwrap_or(Value::Null);
    let bodies: Vec<Value> = match app.session.world_state() {
        Ok(world) => {
            let hidden = &app.session.visibility.hidden_bodies;
            world
                .bodies
                .iter()
                .map(|body| {
                    let mesh = body.mesh();
                    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
                    for p in &mesh.positions {
                        for (k, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                            lo[k] = lo[k].min(v);
                            hi[k] = hi[k].max(v);
                        }
                    }
                    let known = lo.iter().chain(&hi).all(|v| v.is_finite());
                    json!({
                        "name": body.name,
                        "size_mm": known.then(|| [round(hi[0] - lo[0]), round(hi[1] - lo[1]), round(hi[2] - lo[2])]),
                        "from": known.then(|| lo.map(round)),
                        "to": known.then(|| hi.map(round)),
                        "hidden": hidden.contains(&body.name).then_some(true),
                    })
                })
                .collect()
        }
        Err(e) => vec![json!({"error": e.to_string()})],
    };
    let print = crate::print_check::report(app).map(|report| {
        json!({
            "verdict": report.verdict(),
            "size_mm": report.size.map(round),
            "flat_on_plate_mm2": round(report.contact),
            "overhang_mm2": round(report.overhang),
            "plate_mm": report.plate,
        })
    });
    let list = |key: &str| inspect.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
    let parameters: Vec<Value> = list("params")
        .iter()
        .filter(|p| p.get("model").and_then(Value::as_bool) != Some(true))
        .map(|p| json!({"name": p["name"], "expression": p["expression"], "error": p.get("error").filter(|e| !e.is_null())}))
        .collect();
    let failing: Vec<Value> =
        list("timeline").iter().filter(|f| f.get("error").is_some_and(|e| !e.is_null())).map(|f| json!({"feature": f["name"], "error": f["error"]})).collect();
    json!({
        "bodies": bodies,
        "print": print,
        "parameters": parameters,
        "open_sketch": inspect.get("active_sketch").filter(|s| !s.is_null()),
        "failing_features": (!failing.is_empty()).then_some(failing),
    })
}

/// `look`: the brief, with the sketches and the features in order.
fn look(app: &mut SolveApp) -> Value {
    let mut design = brief(app);
    let inspect = app.session.execute("document.inspect", &json!({})).unwrap_or(Value::Null);
    let keep = |key: &str, fields: &[&str]| -> Vec<Value> {
        inspect
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|row| Value::Object(fields.iter().filter_map(|f| row.get(*f).filter(|v| !v.is_null()).map(|v| (f.to_string(), v.clone()))).collect()))
            .collect()
    };
    if let Some(design) = design.as_object_mut() {
        design.insert("name".into(), inspect.get("name").cloned().unwrap_or(Value::Null));
        design.insert("sketches".into(), json!(keep("sketches", &["id", "name", "profiles", "status"])));
        design.insert("features".into(), json!(keep("timeline", &["id", "name", "type", "error", "warning", "suppressed"])));
    }
    design
}

fn catalogue(app: &mut SolveApp) -> &[(String, String, String)] {
    if app.assistant.catalogue.is_empty() {
        let rows = app.session.execute("engine.commands", &json!({})).unwrap_or(Value::Null);
        let text = |row: &Value, key: &str| row.get(key).and_then(Value::as_str).unwrap_or("").to_string();
        app.assistant.catalogue = rows.as_array().into_iter().flatten().map(|row| (text(row, "id"), text(row, "label"), text(row, "params"))).collect();
    }
    &app.assistant.catalogue
}

/// Whether a command is one the assistant may know of at all: the design's, not the program's.
fn offered(id: &str) -> bool {
    const NOT_ITS: &[&str] = &[
        "file.", "doc.", "app.", "prefs.", "settings.", "plugin.", "diagnostics.", "panel.", "tab.", "browser.", "layout.", "render.", "view.", "canvas.",
        "select.", "note.", "config.", "engine.", "document.metadata", "agent.", "window.", "keymap.", "update.", "tickets.",
    ];
    !id.is_empty() && !NOT_ITS.iter().any(|prefix| id.starts_with(prefix))
}

fn clip(text: &str, most: usize) -> String {
    if text.chars().count() <= most { text.to_string() } else { format!("{}…", text.chars().take(most).collect::<String>()) }
}

/// `find`: the commands whose id, label or parameters hold the query's words, best first.
fn find(app: &mut SolveApp, query: &str) -> Value {
    let words: Vec<String> = query.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).map(str::to_owned).collect();
    let mut hits: Vec<(usize, Value)> = catalogue(app)
        .iter()
        .filter(|(id, _, _)| offered(id))
        .filter_map(|(id, label, params)| {
            let (id_l, label_l, params_l) = (id.to_lowercase(), label.to_lowercase(), params.to_lowercase());
            let score: usize = words.iter().map(|w| 6 * usize::from(id_l.contains(w)) + 4 * usize::from(label_l.contains(w)) + usize::from(params_l.contains(w))).sum();
            (score > 0).then(|| (score, json!({"command": id, "does": label, "parameters_start": clip(params, 140)})))
        })
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0));
    let found: Vec<Value> = hits.into_iter().take(12).map(|(_, hit)| hit).collect();
    if found.is_empty() { json!({"found": [], "note": "No command matches. Try other words, or build it from sketches, extrudes and cuts."}) } else { json!({"found": found}) }
}

/// `describe`: a command's parameters as Forma documents them.
fn describe(app: &mut SolveApp, ids: &[String]) -> Value {
    let rows = catalogue(app);
    let told: Vec<Value> = ids
        .iter()
        .take(4)
        .map(|id| match rows.iter().find(|(known, _, _)| known == id).filter(|_| offered(id)) {
            Some((id, label, params)) => json!({"command": id, "does": label, "parameters": clip(params, 2600)}),
            None => json!({"command": id, "error": "No such command. Use `find`."}),
        })
        .collect();
    json!({ "commands": told })
}

/// What a step reads as on the card: the command's name and what it was given a name or size.
fn step_text(app: &mut SolveApp, id: &str, params: &Value) -> String {
    let label = catalogue(app).iter().find(|(known, _, _)| known == id).map(|(_, label, _)| label.clone()).filter(|l| !l.is_empty()).unwrap_or_else(|| id.to_string());
    let said = ["name", "body_name", "expression", "distance", "radius", "diameter", "thickness", "feature"]
        .iter()
        .filter_map(|key| params.get(*key))
        .filter_map(|v| v.as_str().map(str::to_owned).or_else(|| v.as_f64().map(|n| n.to_string())))
        .take(2)
        .collect::<Vec<_>>()
        .join(" · ");
    if said.is_empty() { label } else { format!("{label}: {}", clip(&said, 48)) }
}

/// The part of a command's answer worth the model's reading.
fn outcome(result: &Value) -> Value {
    const KEEP: &[&str] = &["name", "feature", "sketch", "profiles", "created_bodies", "changed_bodies", "removed_bodies", "warning", "errors", "failing", "deleted"];
    match result.as_object() {
        Some(fields) => Value::Object(
            fields.iter().filter(|(key, value)| KEEP.contains(&key.as_str()) && !value.is_null() && value.as_array().is_none_or(|a| !a.is_empty())).map(|(k, v)| (k.clone(), v.clone())).collect(),
        ),
        None => Value::Null,
    }
}

/// `run`: each command through the gate and then as `engine.execute` runs it.
fn run(app: &mut SolveApp, commands: &[Value]) -> Value {
    let mut done = Vec::new();
    let mut failed = None;
    for (index, entry) in commands.iter().take(MAX_COMMANDS).enumerate() {
        let id = entry.get("command").and_then(Value::as_str).unwrap_or("").trim().to_string();
        let params = entry.get("params").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
        let text = step_text(app, &id, &params);
        let allowed = offered(&id) && matches!(crate::agent_chat::gate::command(&id, &params, usize::MAX), crate::agent_chat::gate::Verdict::Run { .. });
        let allowed = allowed && catalogue(app).iter().any(|(known, _, _)| *known == id);
        let result = if allowed {
            crate::control::execute(app, &id, params)
        } else if offered(&id) && !catalogue(app).iter().any(|(known, _, _)| *known == id) {
            Err(format!("There is no command `{id}`. Use `find` to look for the one you mean."))
        } else {
            Err(format!("`{id}` is not the assistant's to run: it works on the design only. Tell the person how to do it themselves."))
        };
        match result {
            Ok(value) => {
                app.assistant.changed = true;
                app.assistant.items.push(Item::Step { text, ok: true });
                done.push(json!({"command": id, "made": outcome(&value)}));
            }
            Err(error) => {
                app.assistant.items.push(Item::Step { text, ok: false });
                failed = Some(json!({"step": index + 1, "command": id, "error": clip(&error, 900)}));
                break;
            }
        }
    }
    let skipped = commands.len().saturating_sub(MAX_COMMANDS);
    json!({
        "done": done,
        "failed": failed,
        "not_run": failed.as_ref().map(|_| commands.len().saturating_sub(done.len() + 1)).filter(|n| *n > 0),
        "too_many": (skipped > 0).then(|| format!("{skipped} commands past the first {MAX_COMMANDS} were not run; send them in another call")),
        "design": brief(app),
    })
}

/// Whether `run` would pass this command on to Forma, whatever its parameters say.
pub fn would_run(app: &mut SolveApp, id: &str) -> bool {
    offered(id)
        && matches!(crate::agent_chat::gate::command(id, &json!({}), usize::MAX), crate::agent_chat::gate::Verdict::Run { .. })
        && catalogue(app).iter().any(|(known, _, _)| known == id)
}

/// One tool call of the model: its name and its arguments as the JSON text it wrote.
fn call_tool(app: &mut SolveApp, name: &str, arguments: &str) -> String {
    let args: Value = match serde_json::from_str(if arguments.trim().is_empty() { "{}" } else { arguments }) {
        Ok(args) => args,
        Err(e) => return json!({"error": format!("The arguments were not valid JSON: {e}")}).to_string(),
    };
    let answer = match name {
        "run" => match args.get("commands").and_then(Value::as_array) {
            Some(commands) if !commands.is_empty() => run(app, commands),
            _ => json!({"error": "`commands` must be a list of {command, params}."}),
        },
        "look" => look(app),
        "find" => find(app, args.get("query").and_then(Value::as_str).unwrap_or("")),
        "describe" => {
            let ids: Vec<String> = match args.get("commands") {
                Some(Value::Array(list)) => list.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
                Some(Value::String(one)) => vec![one.clone()],
                _ => Vec::new(),
            };
            describe(app, &ids)
        }
        other => json!({"error": format!("No tool `{other}`. The tools are run, look, find and describe.")}),
    };
    clip(&answer.to_string(), MAX_RESULT)
}

/// The messages a request carries: the guide, then as much of the conversation's end as fits,
/// starting at one of the person's own messages so no tool answer is left without its call.
fn outgoing(messages: &[Value]) -> Vec<Value> {
    let mut start = 0;
    let size = |from: usize| messages[from..].iter().map(|m| m.to_string().len()).sum::<usize>();
    while size(start) > MAX_HISTORY {
        match messages.iter().enumerate().skip(start + 1).find(|(_, m)| m["role"] == "user") {
            Some((next, _)) => start = next,
            None => break,
        }
    }
    std::iter::once(json!({"role": "system", "content": GUIDE})).chain(messages[start..].iter().cloned()).collect()
}

fn request(app: &mut SolveApp) {
    let (Some(url), Some(post)) = (address(app), app.services.assistant_post.clone()) else {
        app.assistant.items.push(Item::Problem(app.tr_label("The assistant is not set up here.").to_string()));
        app.assistant.waiting = false;
        return;
    };
    let body = json!({"messages": outgoing(&app.assistant.messages), "tools": tools()});
    app.assistant.waiting = true;
    post(&format!("{url}/chat"), body.to_string().into_bytes(), app.assistant.tx.clone());
}

/// Send what the person wrote. The chat opens if it was not.
pub fn send(app: &mut SolveApp, text: &str) {
    let text = clip(text.trim(), MAX_MESSAGE);
    if text.is_empty() || app.assistant.waiting {
        return;
    }
    app.assistant.open = true;
    app.assistant.items.push(Item::You(text.clone()));
    // The model cannot see: each message comes with the design as it stands.
    let design = brief(app);
    app.assistant.messages.push(json!({"role": "user", "content": format!("{text}\n\n[The design now: {design}]")}));
    app.assistant.rounds = 0;
    app.assistant.holds = 0;
    app.assistant.again = None;
    app.assistant.undo_at = Some(app.session.undo.len());
    app.assistant.to_end = true;
    request(app);
}

/// The message is answered: everything it changed is one step to undo.
fn finish(app: &mut SolveApp) {
    app.assistant.waiting = false;
    app.assistant.again = None;
    if let Some(at) = app.assistant.undo_at.take()
        && app.session.undo.len() > at + 1
    {
        app.session.undo.truncate(at + 1);
    }
    if std::mem::take(&mut app.assistant.changed) {
        app.fit_view();
    }
    app.assistant.to_end = true;
}

/// Stop the message being answered. What it already changed stays, as one step to undo.
pub fn stop(app: &mut SolveApp) {
    if app.assistant.waiting {
        // A message that is only waiting its turn has no request out, so no answer to throw away.
        if app.assistant.again.take().is_none() {
            app.assistant.stale += 1;
        }
        app.assistant.items.push(Item::Problem(app.tr_label("Stopped.").to_string()));
        forget_unanswered(app);
        finish(app);
    }
}

/// Take the message that got no answer out of what the model is sent, with whatever tool calls
/// it had got to: left in, they would make the next request one the service refuses. What it
/// built stays in the design, and the next message says how the design stands.
fn forget_unanswered(app: &mut SolveApp) {
    while let Some(message) = app.assistant.messages.pop() {
        if message["role"] == "user" {
            break;
        }
    }
}

/// Start over: an empty conversation on the same design.
pub fn new_chat(app: &mut SolveApp) {
    stop(app);
    app.assistant.items.clear();
    app.assistant.messages.clear();
}

/// What a failed request says to the person.
fn problem(app: &SolveApp, status: u16, body: &[u8]) -> String {
    let said = serde_json::from_slice::<Value>(body).ok().and_then(|v| v.pointer("/error/message").and_then(Value::as_str).map(str::to_owned));
    match (status, said) {
        (429, Some(said)) if said.contains("per day") || said.contains("for today") => app.tr_label("The assistant has reached its limit for today. Try again tomorrow.").to_string(),
        (429, _) => app.tr_label("The assistant is busy: too many requests. Try again in a minute.").to_string(),
        (_, Some(said)) => clip(&said, 300),
        (status, None) => format!("{} ({status})", app.tr_label("The assistant could not answer.")),
    }
}

/// How long a refusal for a limit asks to wait, in seconds, when that is short enough to sit
/// out: the service says "…try again in 25.38s" (or `1m3s`, `350ms`). A day's limit, a longer
/// wait and a refusal that names no time are not waited for.
fn turn_in(body: &[u8]) -> Option<f64> {
    let said = serde_json::from_slice::<Value>(body).ok()?.pointer("/error/message")?.as_str()?.to_owned();
    if said.contains("per day") {
        return None;
    }
    let mut rest = said.split("try again in ").nth(1)?;
    let (mut total, mut found) = (0.0, false);
    loop {
        let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
        let Some(value) = rest.get(..end).and_then(|n| n.parse::<f64>().ok()) else { break };
        let unit = rest.get(end..).unwrap_or("");
        let (scale, taken) = if unit.starts_with("ms") {
            (0.001, 2)
        } else if unit.starts_with('h') {
            (3600.0, 1)
        } else if unit.starts_with('m') {
            (60.0, 1)
        } else if unit.starts_with('s') {
            (1.0, 1)
        } else {
            break;
        };
        total += value * scale;
        found = true;
        rest = unit.get(taken..).unwrap_or("");
    }
    (found && total.is_finite() && (0.0..=MAX_HOLD).contains(&total)).then_some(total)
}

/// Take what arrived: an answer ends the message, tool calls are run and answered.
fn poll(app: &mut SolveApp) {
    if app.assistant.waiting && app.assistant.again.is_some_and(|at| web_time::Instant::now() >= at) {
        app.assistant.again = None;
        request(app);
    }
    loop {
        let reply = match app.assistant.rx.lock() {
            Ok(rx) => rx.try_recv().ok(),
            Err(_) => None,
        };
        let Some(reply) = reply else { return };
        if app.assistant.stale > 0 {
            app.assistant.stale -= 1;
            continue;
        }
        if !app.assistant.waiting {
            continue;
        }
        let (status, body) = match reply {
            Ok(answer) => answer,
            Err(e) => {
                app.assistant.items.push(Item::Problem(format!("{} {}", app.tr_label("The assistant could not be reached."), clip(&e, 200))));
                forget_unanswered(app);
                finish(app);
                continue;
            }
        };
        let message = serde_json::from_slice::<Value>(&body).ok().and_then(|v| v.pointer("/choices/0/message").cloned());
        let Some(message) = message.filter(|_| status == 200) else {
            // Over the service's limit for the minute: wait it out and ask again, a few times.
            if status == 429
                && app.assistant.holds < MAX_HOLDS
                && let Some(wait) = turn_in(&body)
            {
                app.assistant.holds += 1;
                let wait = std::time::Duration::try_from_secs_f64(wait + 0.5).unwrap_or(std::time::Duration::from_secs(30));
                app.assistant.again = Some(web_time::Instant::now() + wait);
                continue;
            }
            let said = problem(app, status, &body);
            app.assistant.items.push(Item::Problem(said));
            forget_unanswered(app);
            finish(app);
            continue;
        };
        let content = message.get("content").and_then(Value::as_str).unwrap_or("").trim().to_string();
        let calls: Vec<Value> = message.get("tool_calls").and_then(Value::as_array).cloned().unwrap_or_default();
        if calls.is_empty() {
            app.assistant.messages.push(json!({"role": "assistant", "content": content}));
            let said = if content.is_empty() { app.tr_label("Done.").to_string() } else { content };
            app.assistant.items.push(Item::Forma(said));
            finish(app);
            continue;
        }
        // Only what the next request needs goes back: the model's other fields are its own.
        let kept: Vec<Value> = calls
            .iter()
            .map(|call| {
                json!({"id": call["id"], "type": "function", "function": {"name": call.pointer("/function/name"), "arguments": call.pointer("/function/arguments").and_then(Value::as_str).unwrap_or("{}")}})
            })
            .collect();
        app.assistant.messages.push(json!({"role": "assistant", "content": content, "tool_calls": kept}));
        for call in &calls {
            let name = call.pointer("/function/name").and_then(Value::as_str).unwrap_or("").to_string();
            let arguments = call.pointer("/function/arguments").and_then(Value::as_str).unwrap_or("{}").to_string();
            let answer = call_tool(app, &name, &arguments);
            app.assistant.messages.push(json!({"role": "tool", "tool_call_id": call["id"], "content": answer}));
        }
        app.assistant.to_end = true;
        app.assistant.rounds += 1;
        if app.assistant.rounds >= MAX_ROUNDS {
            app.assistant.items.push(Item::Problem(app.tr_label("That took too many steps, so I stopped. What is built stays; say what to do next.").to_string()));
            // The next message starts clean: a note stands in for the answer that never came.
            app.assistant.messages.push(json!({"role": "assistant", "content": "(stopped: too many steps)"}));
            finish(app);
        } else {
            request(app);
        }
    }
}

/// Whether the chat has the design's view now.
fn present(app: &SolveApp) -> bool {
    available(app) && !app.home.open && !crate::render_workspace::active(app)
}

/// Whether the open chat stands over a phone's view, where the compass and the pill are.
pub(crate) fn over_the_top(app: &SolveApp) -> bool {
    app.phone.on && app.assistant.open && present(app)
}

/// The chat and, shut, its button: a card in the view's lower right corner on a desktop; on a
/// phone a sheet under the top bar, where the keyboard cannot cover it, opened from the bar.
pub(crate) fn show(app: &mut SolveApp, ctx: &egui::Context, rect: Rect) {
    app.assistant.rect = None;
    poll(app);
    if app.assistant.waiting {
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
    }
    if !present(app) {
        return;
    }
    let t = Tokens::get();
    let phone = app.phone.on;
    if !app.assistant.open {
        if !phone {
            let anchor = pos2(rect.right() - t.space_16, rect.bottom() - t.space_16 - 56.0);
            let mut pressed = false;
            let stood = crate::print_check::card(ctx, "forma_assistant_button", anchor, Align2::RIGHT_BOTTOM, None, |ui| pressed = launcher(ui, app.tr_label("Ask Forma")));
            app.assistant.rect = Some(stood);
            if pressed {
                app.assistant.open = true;
                app.assistant.to_end = true;
            }
        }
        return;
    }
    let (anchor, pivot, width, room) = if phone {
        (pos2(rect.center().x, rect.top() + t.space_8), Align2::CENTER_TOP, rect.width() - t.space_8 * 2.0 - (t.space_8 + t.space_4) * 2.0, (rect.height() * 0.34).max(120.0))
    } else {
        (pos2(rect.right() - t.space_16, rect.bottom() - t.space_16 - 56.0), Align2::RIGHT_BOTTOM, 320.0, (rect.height() * 0.5).clamp(160.0, 420.0))
    };
    let items = app.assistant.items.clone();
    let waiting = app.assistant.waiting;
    let holding = app.assistant.again.is_some();
    let mut draft = std::mem::take(&mut app.assistant.draft);
    let to_end = std::mem::take(&mut app.assistant.to_end);
    let (mut close, mut fresh, mut sent, mut halt) = (false, false, false, false);
    let stood = {
        let app = &*app;
        crate::print_check::card(ctx, "forma_assistant", anchor, pivot, Some(width), |ui| {
            (close, fresh) = header(ui, app.tr_label("Forma assistant"), !items.is_empty());
            ui.add_space(t.space_4);
            if items.is_empty() {
                note(ui, app.tr_label("Say what to make or change: a hook for a 20 mm shelf, make it 10 mm wider, round the corners."), t.text_dim);
            } else {
                conversation(ui, &items, waiting, holding, room, to_end);
            }
            ui.add_space(t.space_8);
            (sent, halt) = composer(ui, &mut draft, waiting, app.tr_label("Describe it…"));
        })
    };
    app.assistant.rect = Some(stood);
    app.assistant.draft = draft;
    if halt {
        stop(app);
    }
    if sent {
        let text = std::mem::take(&mut app.assistant.draft);
        send(app, &text);
    }
    if fresh {
        new_chat(app);
    }
    if close {
        app.assistant.open = false;
    }
}

/// The chat's button on a desktop: its mark and its name.
fn launcher(ui: &mut egui::Ui, words: &str) -> bool {
    let t = Tokens::get();
    let galley = ui.painter().layout_no_wrap(words.to_owned(), crate::ui_kit::type_face::semibold(t.font_small), t.text);
    let mark = 18.0;
    let height = galley.size().y.max(ui.spacing().interact_size.y.min(28.0));
    let (row, response) = ui.allocate_exact_size(vec2(mark + t.space_8 + galley.size().x, height), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    solidcraft_ui_registry::publish_handle("assistant:open", row.center());
    if response.hovered() {
        ui.painter().rect_filled(row.expand2(vec2(t.space_4, 0.0)), t.radius_sm, t.hover);
    }
    crate::icons::paint_icon(ui.painter(), Rect::from_center_size(pos2(row.left() + mark / 2.0, row.center().y), vec2(mark, mark)), "assistant", 1.0);
    ui.painter().galley(pos2(row.left() + mark + t.space_8, row.center().y - galley.size().y / 2.0), galley, t.text);
    response.clicked()
}

/// The chat's top line: its name, New chat once there is a conversation, and the close button.
/// Returns (close, new chat).
fn header(ui: &mut egui::Ui, title: &str, started: bool) -> (bool, bool) {
    let t = Tokens::get();
    let name = ui.painter().layout_no_wrap(title.to_owned(), crate::ui_kit::type_face::semibold(t.font_label), t.text);
    let side = ui.spacing().interact_size.y.clamp(24.0, 36.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), side.max(name.size().y)), Sense::hover());
    ui.painter().galley(pos2(rect.left(), rect.center().y - name.size().y / 2.0), name, t.text);
    let slot = |n: f32| Rect::from_center_size(pos2(rect.right() - side / 2.0 - side * n, rect.center().y), vec2(side, side));
    solidcraft_ui_registry::publish_handle("assistant:close", slot(0.0).center());
    let close = crate::ui_kit::quiet_icon_button_at(ui, slot(0.0), "close", "Close").clicked();
    let fresh = started && {
        solidcraft_ui_registry::publish_handle("assistant:new", slot(1.0).center());
        crate::ui_kit::quiet_icon_button_at(ui, slot(1.0), "plus", "New chat").clicked()
    };
    (close, fresh)
}

fn note(ui: &mut egui::Ui, words: &str, color: egui::Color32) {
    let t = Tokens::get();
    let galley = ui.painter().layout(words.to_owned(), egui::FontId::proportional(t.font_small), color, ui.available_width());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), Sense::hover());
    ui.painter().galley(rect.min, galley, color);
}

/// The conversation, newest at the bottom, in at most `room` of height.
fn conversation(ui: &mut egui::Ui, items: &[Item], waiting: bool, holding: bool, room: f32, to_end: bool) {
    let t = Tokens::get();
    let width = ui.available_width();
    egui::ScrollArea::vertical().id_salt("forma_assistant_talk").max_height(room).auto_shrink([false, true]).stick_to_bottom(true).show(ui, |ui| {
        ui.set_width(width - t.space_8);
        let wide = ui.available_width();
        for (index, item) in items.iter().enumerate() {
            // A long run of steps that worked folds to its count and its last three, once the
            // message is answered: the person wants the result, not the log.
            let ok_step = |i: usize| matches!(items.get(i), Some(Item::Step { ok: true, .. }));
            if ok_step(index) {
                let first = (0..=index).rev().take_while(|i| ok_step(*i)).last().unwrap_or(index);
                let last = (index..items.len()).take_while(|i| ok_step(*i)).last().unwrap_or(index);
                let (run, live) = (last - first + 1, waiting && last + 1 == items.len());
                if run > 5 && !live && index + 3 <= last {
                    if index == first {
                        ui.add_space(t.space_2);
                        let words = format!("{} {}", run - 3, solidcraft_ui_text::tr_label("steps, then"));
                        let galley = ui.painter().layout_no_wrap(words, egui::FontId::proportional(t.font_micro), t.text_dim);
                        let (line, _) = ui.allocate_exact_size(vec2(wide, galley.size().y), Sense::hover());
                        ui.painter().galley(pos2(line.left() + t.space_12, line.top()), galley, t.text_dim);
                    }
                    continue;
                }
            }
            match item {
                Item::You(text) => {
                    ui.add_space(t.space_8);
                    let galley = ui.painter().layout(text.clone(), egui::FontId::proportional(t.font_small), t.text, wide * 0.82 - t.space_8 * 2.0);
                    let size = galley.size() + vec2(t.space_8 * 2.0, t.space_4 * 2.0);
                    let (line, _) = ui.allocate_exact_size(vec2(wide, size.y), Sense::hover());
                    let bubble = Rect::from_min_size(pos2(line.right() - size.x, line.top()), size);
                    ui.painter().rect_filled(bubble, t.radius_md, t.hover);
                    ui.painter().galley(bubble.min + vec2(t.space_8, t.space_4), galley, t.text);
                    solidcraft_ui_registry::publish_handle(&format!("assistant:item:{index}:you"), bubble.center());
                }
                Item::Forma(text) => {
                    ui.add_space(t.space_8);
                    let galley = ui.painter().layout(text.clone(), egui::FontId::proportional(t.font_small), t.text, wide);
                    let (line, _) = ui.allocate_exact_size(vec2(wide, galley.size().y), Sense::hover());
                    ui.painter().galley(line.min, galley, t.text);
                    solidcraft_ui_registry::publish_handle(&format!("assistant:item:{index}:forma"), line.center());
                }
                Item::Step { text, ok } => {
                    ui.add_space(t.space_2);
                    let color = if *ok { t.text_dim } else { t.error };
                    let galley = ui.painter().layout(text.clone(), egui::FontId::proportional(t.font_micro), color, wide - t.space_12);
                    let (line, _) = ui.allocate_exact_size(vec2(wide, galley.size().y), Sense::hover());
                    ui.painter().circle_filled(pos2(line.left() + t.space_2 + 1.0, line.top() + galley.size().y.min(14.0) / 2.0), 2.0, if *ok { t.form_success } else { t.error });
                    ui.painter().galley(pos2(line.left() + t.space_12, line.top()), galley, color);
                    solidcraft_ui_registry::publish_handle(&format!("assistant:item:{index}:step"), line.center());
                }
                Item::Problem(text) => {
                    ui.add_space(t.space_8);
                    let galley = ui.painter().layout(text.clone(), egui::FontId::proportional(t.font_small), t.error, wide);
                    let (line, _) = ui.allocate_exact_size(vec2(wide, galley.size().y), Sense::hover());
                    ui.painter().galley(line.min, galley, t.error);
                    solidcraft_ui_registry::publish_handle(&format!("assistant:item:{index}:problem"), line.center());
                }
            }
        }
        if waiting {
            ui.add_space(t.space_8);
            let dots = ".".repeat(1 + (ui.input(|i| i.time) * 2.5) as usize % 3);
            let words = solidcraft_ui_text::tr_label(if holding { "Waiting for the model's turn" } else { "Working" });
            let galley = ui.painter().layout_no_wrap(format!("{words}{dots}"), egui::FontId::proportional(t.font_small), t.text_dim);
            let (line, _) = ui.allocate_exact_size(vec2(wide, galley.size().y), Sense::hover());
            ui.painter().galley(line.min, galley, t.text_dim);
        }
        ui.add_space(t.space_2);
        if to_end {
            ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
        }
    });
}

/// The field and its button: Send, or Stop while a message is being answered. Returns (send, stop).
fn composer(ui: &mut egui::Ui, draft: &mut String, waiting: bool, hint: &str) -> (bool, bool) {
    let t = Tokens::get();
    let whole = ui.available_width();
    let height = ui.spacing().interact_size.y;
    let button = height.max(32.0);
    let (mut sent, mut halt) = (false, false);
    ui.horizontal(|ui| {
        let field = (whole - button - t.space_8).max(80.0);
        let inner = ui.allocate_ui(vec2(field, height), |ui| {
            ui.set_width(field);
            let (enter, _) = crate::ui_kit::text_field(ui, draft, hint);
            enter
        });
        solidcraft_ui_registry::publish_handle("assistant:field", inner.response.rect.center());
        ui.add_space(t.space_8);
        let (slot, _) = ui.allocate_exact_size(vec2(button, button.max(height)), Sense::hover());
        let face = Rect::from_center_size(slot.center(), vec2(button, button));
        solidcraft_ui_registry::publish_handle("assistant:send", face.center());
        let ready = waiting || !draft.trim().is_empty();
        let response = ui.interact(face, ui.make_persistent_id("forma_assistant_send"), Sense::click());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ready, if waiting { "Stop" } else { "Send" }));
        ui.painter().circle_filled(face.center(), button / 2.0 - 2.0, if ready { t.form_primary_fill } else { t.hover });
        let mark = Rect::from_center_size(face.center(), vec2(16.0, 16.0));
        if waiting {
            // A square: stop.
            ui.painter().rect_filled(Rect::from_center_size(face.center(), vec2(9.0, 9.0)), 2, crate::ui_kit::ribbon::on_primary(&t));
        } else if ready {
            crate::ui_kit::icons::paint_app_bar(ui.painter(), mark, "send", 1.0);
        } else {
            crate::icons::paint_icon(ui.painter(), mark, "send", 0.5);
        }
        if waiting {
            halt = response.clicked();
        } else {
            sent = ready && (response.clicked() || inner.inner);
        }
    });
    (sent, halt)
}

/// The control channel's `ui.assistant`: `url` sets the address for this run, `open` shows or
/// hides the chat, `say` sends a message as the person would, `new` starts over, `stop` stops.
/// Answers with the conversation as the person sees it.
pub(crate) fn control(app: &mut SolveApp, p: &Value) -> Value {
    if let Some(url) = p.get("url").and_then(Value::as_str) {
        app.assistant.url = Some(url.to_string());
    }
    if p.get("new").and_then(Value::as_bool) == Some(true) {
        new_chat(app);
    }
    if p.get("stop").and_then(Value::as_bool) == Some(true) {
        stop(app);
    }
    if let Some(open) = p.get("open").and_then(Value::as_bool) {
        app.assistant.open = open;
    }
    if let Some(text) = p.get("say").and_then(Value::as_str) {
        send(app, text);
    }
    poll(app);
    let items: Vec<Value> = app
        .assistant
        .items
        .iter()
        .map(|item| match item {
            Item::You(text) => json!({"you": text}),
            Item::Forma(text) => json!({"forma": text}),
            Item::Step { text, ok } => json!({"step": text, "ok": ok}),
            Item::Problem(text) => json!({"problem": text}),
        })
        .collect();
    json!({"available": available(app), "open": app.assistant.open, "waiting": app.assistant.waiting, "holding": app.assistant.again.is_some(), "holds": app.assistant.holds, "rounds": app.assistant.rounds, "items": items, "undo": app.session.undo.len()})
}

/// The model's side of the conversation, for tests and for reading what was sent.
pub fn transcript(app: &SolveApp) -> Vec<Value> {
    app.assistant.messages.clone()
}

/// The whole of a request as it would go out now, for tests.
pub fn request_body(app: &SolveApp) -> Value {
    json!({"messages": outgoing(&app.assistant.messages), "tools": tools()})
}
