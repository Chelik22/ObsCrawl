//! `obscrawl serve` — a local HTTP control API over the same tools the MCP
//! server and the CLI use.
//!
//! Binds 127.0.0.1 by default and refuses non-loopback hosts unless
//! `--allow-remote` is passed. This server is a control API, not a scraping
//! path: every web request still goes through the obscura engine.

use std::io::Read;
use std::sync::Arc;
use std::thread;

use anyhow::{Context, Result};
use serde_json::json;
use tiny_http::{Response, Server};

use crate::mcp;

pub struct ServeArgs {
    pub host: String,
    pub port: u16,
    pub workers: usize,
    pub allow_remote: bool,
}

fn is_loopback(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "localhost" | "::1" | "[::1]")
}

/// Pure router: method + path + body -> (http status, json body). Exposed
/// for offline tests; real requests arrive through tiny_http.
pub fn handle(method: &str, path: &str, body: Option<&str>) -> (u16, String) {
    let path = path.split('?').next().unwrap_or(path);
    match (method.to_ascii_uppercase().as_str(), path) {
        ("GET", "/health") => (
            200,
            json!({
                "ok": true,
                "name": "obscrawl",
                "version": env!("CARGO_PKG_VERSION"),
            })
            .to_string(),
        ),
        ("GET", "/") => (
            200,
            json!({
                "ok": true,
                "endpoints": {
                    "GET /health": "liveness + version",
                    "POST /v1/fetch": "fetch tool arguments (url, format, selector, wait, ...)",
                    "POST /v1/scrape": "scrape tool arguments (urls, format, ...)",
                    "POST /v1/crawl": "crawl tool arguments (url, limit, max_depth, ...)",
                    "POST /v1/map": "map tool arguments (url, limit, search)",
                    "POST /v1/screenshot": "screenshot tool arguments (url, output, ...)",
                    "POST /v1/act": "act tool arguments (url, actions, screenshot, ...)"
                }
            })
            .to_string(),
        ),
        ("POST", p) if p.starts_with("/v1/") => {
            let tool = &p["/v1/".len()..];
            let raw = match body {
                Some(b) if !b.trim().is_empty() => b,
                _ => "{}",
            };
            let parsed: serde_json::Value = match serde_json::from_str(raw) {
                Ok(v) => v,
                Err(e) => {
                    return (
                        400,
                        json!({"ok": false, "error": format!("bad JSON body: {e}")}).to_string(),
                    )
                }
            };
            match mcp::call_tool(tool, &parsed) {
                Ok(text) => (200, json!({"ok": true, "result": text}).to_string()),
                Err(e) => (500, json!({"ok": false, "error": format!("{e:#}")}).to_string()),
            }
        }
        _ => (404, json!({"ok": false, "error": "not found"}).to_string()),
    }
}

fn serve_request(mut request: tiny_http::Request) {
    let method = request.method().as_str().to_string();
    let path = request.url().to_string();
    let mut body = String::new();
    if method == "POST" {
        let _ = request.as_reader().read_to_string(&mut body);
    }
    let (status, payload) = handle(&method, &path, if body.is_empty() { None } else { Some(&body) });
    let content_type = tiny_http::Header::from_bytes("Content-Type", "application/json")
        .expect("static header");
    let response = Response::from_string(payload)
        .with_status_code(status)
        .with_header(content_type);
    let _ = request.respond(response);
}

pub fn run(args: &ServeArgs) -> Result<()> {
    if !is_loopback(&args.host) && !args.allow_remote {
        anyhow::bail!(
            "refusing to bind non-loopback host '{}' without --allow-remote: \
             the HTTP API has no authentication and grants full crawl control",
            args.host
        );
    }
    let addr = format!("{}:{}", args.host, args.port);
    let server = Server::http(&addr)
        .map_err(|e| anyhow::anyhow!("binding {addr} (is the port taken?): {e}"))?;
    let server = Arc::new(server);
    eprintln!(
        "obscrawl serve on http://{addr} (local control API; web traffic still goes through the obscura engine)"
    );

    let workers = args.workers.max(1);
    let mut handles = Vec::new();
    for _ in 0..workers {
        let server = Arc::clone(&server);
        handles.push(thread::spawn(move || loop {
            match server.recv() {
                Ok(request) => serve_request(request),
                Err(_) => break,
            }
        }));
    }
    for h in handles {
        let _ = h.join();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_reports_version() {
        let (status, body) = handle("GET", "/health", None);
        assert_eq!(status, 200);
        assert!(body.contains(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn unknown_tool_is_json_error_without_engine() {
        let (status, body) = handle(
            "POST",
            "/v1/teleport",
            Some(r#"{"url":"https://x.dev"}"#),
        );
        assert_eq!(status, 500);
        assert!(body.contains("unknown tool"), "{body}");
    }

    #[test]
    fn bad_json_body_is_400() {
        let (status, body) = handle("POST", "/v1/fetch", Some("{not json"));
        assert_eq!(status, 400);
        assert!(body.contains("bad JSON body"));
    }

    #[test]
    fn unknown_path_is_404() {
        assert_eq!(handle("GET", "/nope", None).0, 404);
        assert_eq!(handle("DELETE", "/v1/fetch", None).0, 404);
    }

    #[test]
    fn root_lists_endpoints() {
        let (status, body) = handle("GET", "/", None);
        assert_eq!(status, 200);
        assert!(body.contains("/v1/fetch"));
    }
}
