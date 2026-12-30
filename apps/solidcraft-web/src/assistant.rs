//! Forma: the assistant's requests in the browser: `fetch` to Forma's proxy, answered on a
//! channel the chat reads each frame. The proxy holds the key; nothing secret is sent from here.

use std::sync::mpsc::Sender;

use wasm_bindgen::JsCast as _;
use wasm_bindgen_futures::{JsFuture, spawn_local};

use crate::files::err;

/// Start the request; the status and the body arrive on `done`.
pub fn post(url: &str, body: Vec<u8>, done: Sender<Result<(u16, Vec<u8>), String>>) {
    let url = url.to_string();
    spawn_local(async move {
        let _ = done.send(send(&url, &body).await);
    });
}

async fn send(url: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
    let window = web_sys::window().ok_or("no window")?;
    let headers = web_sys::Headers::new().map_err(err)?;
    headers.set("Content-Type", "application/json").map_err(err)?;
    let init = web_sys::RequestInit::new();
    init.set_method("POST");
    init.set_headers(&headers);
    init.set_body(&wasm_bindgen::JsValue::from_str(&String::from_utf8_lossy(body)));
    let response = JsFuture::from(window.fetch_with_str_and_init(url, &init)).await.map_err(err)?;
    let response: web_sys::Response = response.dyn_into().map_err(|_| "response cast failed".to_string())?;
    let status = response.status();
    let text = JsFuture::from(response.text().map_err(err)?).await.map_err(err)?;
    Ok((status, text.as_string().unwrap_or_default().into_bytes()))
}
