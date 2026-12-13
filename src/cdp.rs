//! Minimal CDP client for one-off engine jobs (PDF export now, multi-step
//! sessions later). Talks to `obscura serve` over raw HTTP discovery
//! (`/json/list`) and a page-level WebSocket (JSON-RPC).
//!
//! This is a control channel to the engine, not a scraping path: every web
//! request still goes through the engine itself.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

use crate::engine;

pub struct ServeHandle {
    pub child: Child,
    pub addr: String,
}

/// Spawn `obscura serve --port <port> --ready-file <tmp>` and wait for V8
/// initialization. The caller owns the child and must kill it when done.
/// Windows reserves random port ranges (Hyper-V etc.), so up to 12 candidate
/// ports are tried before giving up.
pub fn spawn_serve(
    engine: &PathBuf,
    port: u16,
    ready_file: &Path,
    extra_args: &[String],
    timezone: Option<&str>,
) -> Result<ServeHandle> {
    let _ = std::fs::remove_file(ready_file);
    for attempt in 0..12u16 {
        let candidate = port.saturating_add(attempt * 13);
        // Pre-check: skip ports already taken by another process.
        if std::net::TcpListener::bind(("127.0.0.1", candidate)).is_err() {
            continue;
        }
        let mut cmd = Command::new(engine);
        cmd.arg("serve")
            .arg("--ready-file")
            .arg(ready_file)
            .args(extra_args)
            .args(["--port", &candidate.to_string()])
            .arg("--quiet");
        // Same passthrough as the one-shot commands: effective on Linux.
        if let Some(tz) = timezone {
            cmd.env("OBSCURA_TIMEZONE", tz);
        }
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                return Err(e).with_context(|| format!("spawning {} serve", engine.display()))
            }
        };
        // Wait for this candidate: ready file appears (success), or the
        // child dies early (port was taken after all / bind failed inside).
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut ready_seen = false;
        while Instant::now() < deadline {
            if std::path::Path::new(ready_file).exists() {
                ready_seen = true;
                break;
            }
            match child.try_wait() {
                Ok(Some(_)) => {
                    // The engine exited early: port conflict inside obscura.
                    break;
                }
                Ok(None) => {}
                Err(_) => {}
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if ready_seen {
            let addr = format!("127.0.0.1:{candidate}");
            return Ok(ServeHandle { child, addr });
        }
        // Candidate failed: clean up and try the next port.
        let _ = child.kill();
        let _ = child.wait();
    }
    let _ = std::fs::remove_file(ready_file);
    bail!("no free port found for the CDP server (12 candidates tried)");
}

impl Drop for ServeHandle {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Send one JSON-RPC request over the page WebSocket and wait for the
/// matching response id, skipping events. Returns the `result` object.
fn ws_rpc<S: Read + Write>(
    ws: &mut tungstenite::WebSocket<S>,
    id: u64,
    method: &str,
    params: Value,
    session: Option<&str>,
) -> Result<Value> {
    use tungstenite::Message;
    let mut message = serde_json::json!({"id": id, "method": method, "params": params});
    // CDP carries the session id at the top level of the message.
    if let Some(sid) = session {
        message["sessionId"] = json!(sid);
    }
    ws.send(Message::Text(message.to_string()))?;
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if Instant::now() > deadline {
            bail!("{method}: no response within 20 s");
        }
        match ws.read()? {
            Message::Text(text) => {
                let msg: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
                if msg.get("id").and_then(Value::as_u64) == Some(id) {
                    if let Some(err) = msg.get("error") {
                        bail!("{method}: CDP error {err}");
                    }
                    return Ok(msg
                        .get("result")
                        .cloned()
                        .unwrap_or(serde_json::Value::Null));
                }
            }
            Message::Ping(p) => ws.send(Message::Pong(p))?,
            Message::Close(_) => bail!("{method}: connection closed by engine"),
            _ => {}
        }
    }
}

/// PDF of one URL through a live engine page target (Page.navigate +
/// Page.printToPDF). Returns (pdf bytes, page count if reported).
/// The caller writes the file.
pub fn pdf_via_cdp(
    engine: &PathBuf,
    url: &str,
    timeout_secs: u64,
    stealth: bool,
    user_agent: Option<&str>,
    proxy: Option<&str>,
    timezone: Option<&str>,
) -> Result<(Vec<u8>, Option<u64>)> {
    engine::ensure_http_url(url)?;
    let port: u16 = 19000 + (std::process::id() % 500) as u16;
    let ready = std::env::temp_dir().join(format!("obscrawl-cdp-ready-{}", std::process::id()));
    let mut extra: Vec<String> = Vec::new();
    if stealth {
        extra.push("--stealth".into());
    }
    if let Some(ua) = user_agent {
        extra.extend(["--user-agent".into(), ua.to_string()]);
    }
    if let Some(proxy) = proxy {
        extra.extend(["--proxy".into(), proxy.to_string()]);
    }
    let serve = spawn_serve(engine, port, &ready, &extra, timezone)?;

    let outcome = (|| -> Result<(Vec<u8>, Option<u64>)> {
        let addr = serve.addr.trim().to_string();

        // Browser-level WebSocket: Target.createTarget gives us a fresh page.
        let ws_url = format!("ws://{addr}/devtools/browser");
        let (mut ws, _) = tungstenite::client::connect(&ws_url)
            .with_context(|| format!("connecting to {ws_url}"))?;

        let created = ws_rpc(
            &mut ws,
            1,
            "Target.createTarget",
            json!({"url": url}),
            None,
        )?;
        let target_id = created
            .get("targetId")
            .and_then(Value::as_str)
            .context("createTarget returned no targetId")?
            .to_string();

        // Attach flattened: messages carry sessionId from here on.
        let attached = ws_rpc(
            &mut ws,
            2,
            "Target.attachToTarget",
            json!({"targetId": target_id, "flatten": true}),
            None,
        )?;
        let session = attached
            .get("sessionId")
            .and_then(Value::as_str)
            .context("attachToTarget returned no sessionId")?
            .to_string();

        let send = |ws: &mut tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<TcpStream>>,
                    id: u64,
                    method: &str,
                    params: Value|
         -> Result<Value> { ws_rpc(ws, id, method, params, Some(&session)) };

        send(&mut ws, 3, "Page.enable", json!({}))?;

        // Wait for the page to finish loading: poll readyState through the
        // sync eval (the engine does not await promises over this channel).
        let deadline = Instant::now() + Duration::from_secs(timeout_secs.max(1));
        let mut ready = false;
        let mut poll_id = 10;
        while Instant::now() < deadline {
            poll_id += 1;
            let state = send(&mut ws, poll_id,
                "Runtime.evaluate",
                json!({
                    "expression": "document.readyState",
                    "returnByValue": true,
                }),
            );
            if let Ok(res) = state {
                let v = res
                    .pointer("/result/value")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if v == "complete" {
                    ready = true;
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        let _ = ready;

        let pdf = send(&mut ws, poll_id + 1,
            "Page.printToPDF",
            json!({"printBackground": true}),
        )?;
        let data_b64 = pdf
            .get("data")
            .and_then(Value::as_str)
            .context("printToPDF returned no data")?;
        use base64::Engine as _;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(data_b64)
            .context("decoding printToPDF base64")?;
        let pages = pdf
            .pointer("/result/metadata/pageCount")
            .and_then(Value::as_u64);

        // Clean up the target so the serve process stays tidy.
        let _ = ws_rpc(
            &mut ws,
            99,
            "Target.closeTarget",
            json!({"targetId": target_id}),
            None,
        );
        Ok((bytes, pages))
    })();

    outcome
}

