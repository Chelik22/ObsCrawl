//! `obscrawl mcp` — MCP server over stdio (newline-delimited JSON-RPC 2.0)
//! exposing ObsCrawl's commands as tools for AI agents.
//!
//! Tools never write raw dumps to stdout: everything an agent asks for is
//! wrapped into MCP `content` blocks, so the protocol stream stays clean.
//! Progress goes to stderr.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use serde_json::{json, Value};

use crate::act;
use crate::crawl::{self, CrawlOptions};
use crate::engine;
use crate::fetch::{pick_main_content_selector, MAIN_CONTENT_PROBE_JS};
use crate::map;
use crate::sessions::{load_sessions, SessionPool};
use crate::util::{cleanup_markdown, firecrawl_envelope};

const PROTOCOL_VERSION: &str = "2024-11-05";

pub fn run() -> Result<()> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lines() {
        let line = line.context("reading stdin")?;
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => handle_message(&msg),
            Err(e) => Some(error_response(
                Value::Null,
                -32700,
                format!("parse error: {e}"),
            )),
        };
        if let Some(resp) = response {
            serde_json::to_writer(&mut stdout, &resp).context("writing response")?;
            use std::io::Write;
            writeln!(stdout).context("writing newline")?;
            stdout.flush().context("flushing stdout")?;
        }
    }
    Ok(())
}

/// Route one incoming JSON-RPC message; `None` means "no response needed"
/// (notifications and malformed requests without an id).
pub fn handle_message(msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned().unwrap_or(Value::Null);
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");

    // Notifications (no id) never get a response, per JSON-RPC.
    if msg.get("id").is_none() {
        return None;
    }

    match method {
        "initialize" => {
            // Echo the client's protocol version only when it is a plausible
            // spec date; otherwise answer with the version we implement.
            let requested = msg
                .pointer("/params/protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or("");
            let looks_like_spec_date = requested.len() == 10
                && requested.as_bytes().iter().enumerate().all(|(i, b)| match i {
                    4 | 7 => *b == b'-',
                    _ => b.is_ascii_digit(),
                });
            let version = if looks_like_spec_date {
                requested
            } else {
                PROTOCOL_VERSION
            };
            Some(ok_response(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": {
                        "name": "obscrawl",
                        "version": env!("CARGO_PKG_VERSION"),
                    }
                }),
            ))
        }
        "ping" => Some(ok_response(id, json!({}))),
        "tools/list" => Some(ok_response(id, json!({ "tools": tool_specs() }))),
        "tools/call" => {
            let name = msg.pointer("/params/name").and_then(Value::as_str).unwrap_or("");
            let args = msg.pointer("/params/arguments").cloned().unwrap_or(json!({}));
            match call_tool(name, &args) {
                Ok(text) => Some(ok_response(
                    id,
                    json!({ "content": [text_block(text)], "isError": false }),
                )),
                Err(e) => Some(ok_response(
                    id,
                    json!({ "content": [text_block(format!("{e:#}"))], "isError": true }),
                )),
            }
        }
        other => Some(error_response(
            id,
            -32601,
            format!("method not found: {other}"),
        )),
    }
}

fn text_block(text: impl Into<String>) -> Value {
    json!({ "type": "text", "text": text.into() })
}

fn ok_response(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error_response(id: Value, code: i64, message: String) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tool_specs() -> Value {
    json!([
        {
            "name": "fetch",
            "description": "Fetch one URL through the Obscura headless browser and return its dump: markdown (cleaned), html, text, links, assets or original. Optional CSS selector narrows the dump to part of the page.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string", "description": "Absolute http(s) URL" },
                    "format": { "type": "string", "enum": ["markdown", "html", "text", "links", "assets", "original", "firecrawl-json"], "default": "markdown" },
                    "selector": { "type": "string", "description": "CSS selector to narrow the dump (e.g. `article`)" },
                    "main_content": { "type": "boolean", "description": "Detect the main content container (probe eval) and dump only it", "default": false },
                    "user_agent": { "type": "string" },
                    "proxy": { "type": "string", "description": "Proxy URL passed to the engine (http/socks5)" },
                    "timezone": { "type": "string", "description": "IANA timezone for the page (OBSCURA_TIMEZONE; effective on Linux hosts)" },
                    "wait": { "type": "integer", "description": "Fixed post-load settle, seconds. Omit for adaptive (up to 5 s); lower is faster" },
                    "timeout": { "type": "integer", "description": "Seconds", "default": 45 },
                    "stealth": { "type": "boolean", "default": false },
                    "raw": { "type": "boolean", "description": "Skip Markdown cleanup", "default": false }
                },
                "required": ["url"]
            }
        },
        {
            "name": "scrape",
            "description": "Fetch several URLs sequentially and return each page's dump under a heading.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "urls": { "type": "array", "items": { "type": "string" }, "description": "Absolute http(s) URLs" },
                    "format": { "type": "string", "enum": ["markdown", "html", "text", "links", "firecrawl-json"], "default": "markdown" },
                    "user_agent": { "type": "string" },
                    "proxy": { "type": "string", "description": "Proxy URL passed to the engine (http/socks5)" },
                    "timezone": { "type": "string", "description": "IANA timezone for the page (OBSCURA_TIMEZONE; effective on Linux hosts)" },
                    "timeout": { "type": "integer", "default": 45 },
                    "stealth": { "type": "boolean", "default": false }
                },
                "required": ["urls"]
            }
        },
        {
            "name": "crawl",
            "description": "BFS-crawl a site: one Markdown file per page plus index.json in the output directory. Respects robots.txt by default. Returns a summary; the files are on disk for follow-up reads.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string", "description": "Start URL" },
                    "out_dir": { "type": "string", "description": "Output directory (default: temp obscrawl-mcp-crawl)" },
                    "limit": { "type": "integer", "default": 20 },
                    "max_depth": { "type": "integer", "default": 2 },
                    "concurrency": { "type": "integer", "default": 6 },
                    "wait": { "type": "integer", "description": "Fixed post-load settle per fetch, seconds. Omit for adaptive (returns when quiet, up to 5 s)" },
                    "include": { "type": "string", "description": "Regex a URL must match" },
                    "exclude": { "type": "string", "description": "Regex a URL must not match" },
                    "entire_domain": { "type": "boolean", "default": false },
                    "ignore_robots": { "type": "boolean", "default": false },
                    "user_agent": { "type": "string" },
                    "proxy": { "type": "string", "description": "Proxy URL passed to the engine (http/socks5)" },
                    "timezone": { "type": "string", "description": "IANA timezone for the page (OBSCURA_TIMEZONE; effective on Linux hosts)" },
                    "timeout": { "type": "integer", "default": 45 },
                    "stealth": { "type": "boolean", "default": false }
                },
                "required": ["url"]
            }
        },
        {
            "name": "map",
            "description": "List a site's URLs from sitemap.xml (with sitemap-index support) plus homepage links.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string" },
                    "limit": { "type": "integer", "default": 500 },
                    "search": { "type": "string", "description": "Keep only URLs containing this text" }
                },
                "required": ["url"]
            }
        },
        {
            "name": "screenshot",
            "description": "Capture a full-page PNG of a URL through the Obscura engine and return the file path.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string" },
                    "output": { "type": "string", "description": "PNG path (default: temp file)" },
                    "user_agent": { "type": "string" },
                    "proxy": { "type": "string", "description": "Proxy URL passed to the engine (http/socks5)" },
                    "timezone": { "type": "string", "description": "IANA timezone for the page (OBSCURA_TIMEZONE; effective on Linux hosts)" },
                    "timeout": { "type": "integer", "default": 45 },
                    "stealth": { "type": "boolean", "default": false }
                },
                "required": ["url"]
            }
        },
        {
            "name": "act",
            "description": "Run in-page actions on a URL in order (click / scroll / wait / eval), optionally capturing a PNG of the page state afterwards. Actions run inside one page session; the engine does not await promises, so text results of async actions are unavailable — use the screenshot for the visual state.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string" },
                    "actions": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Ordered steps: `click:<css>`, `scroll:<px|bottom>`, `wait:<ms>`, `eval:<js>`",
                        "examples": [["click:#cookie-accept", "wait:500", "scroll:bottom"]]
                    },
                    "screenshot": { "type": "string", "description": "PNG path to capture after the actions" },
                    "user_agent": { "type": "string" },
                    "proxy": { "type": "string", "description": "Proxy URL passed to the engine (http/socks5)" },
                    "timezone": { "type": "string", "description": "IANA timezone for the page (OBSCURA_TIMEZONE; effective on Linux hosts)" },
                    "timeout": { "type": "integer", "default": 45 },
                    "stealth": { "type": "boolean", "default": false }
                },
                "required": ["url", "actions"]
            }
        },
        {
            "name": "pdf",
            "description": "Render a URL to a browser-grade PDF (print backgrounds on) through a live engine session and return the file path.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string" },
                    "output": { "type": "string", "description": "PDF path (default: temp file)" },
                    "user_agent": { "type": "string" },
                    "proxy": { "type": "string", "description": "Proxy URL passed to the engine (http/socks5)" },
                    "timezone": { "type": "string", "description": "IANA timezone for the page (OBSCURA_TIMEZONE; effective on Linux hosts)" },
                    "timeout": { "type": "integer", "default": 45 },
                    "stealth": { "type": "boolean", "default": false }
                },
                "required": ["url"]
            }
        },
        {
            "name": "llms",
            "description": "Generate an llms.txt for a site: its URL map plus a title and one-line summary per page (heuristic, no LLM). Returns the text.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string" },
                    "limit": { "type": "integer", "default": 20, "description": "Pages to summarize" },
                    "user_agent": { "type": "string" },
                    "proxy": { "type": "string", "description": "Proxy URL passed to the engine (http/socks5)" },
                    "timezone": { "type": "string", "description": "IANA timezone for the page (OBSCURA_TIMEZONE; effective on Linux hosts)" },
                    "timeout": { "type": "integer", "default": 45 },
                    "stealth": { "type": "boolean", "default": false }
                },
                "required": ["url"]
            }
        },
        {
            "name": "pack",
            "description": "Zip a crawl output directory (Markdown files + index.json) into one archive for RAG ingestion. Local files only, no network.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dir": { "type": "string", "description": "Crawl output directory" },
                    "output": { "type": "string", "description": "Zip path (default: <dir>.zip next to the directory)" }
                },
                "required": ["dir"]
            }
        }
    ])
}

fn arg_str(args: &Value, key: &str) -> Option<String> {
    args.get(key).and_then(Value::as_str).map(str::to_string)
}

/// MCP callers may pass write paths; refuse anything that escapes its
/// intended directory via `..` components.
fn reject_parent_dir(path: &std::path::Path, what: &str) -> Result<()> {
    for component in path.components() {
        if component == std::path::Component::ParentDir {
            anyhow::bail!("{what}: parent-directory components are not allowed");
        }
    }
    Ok(())
}

fn arg_usize(args: &Value, key: &str) -> Option<usize> {
    args.get(key).and_then(Value::as_u64).map(|v| v as usize)
}

fn arg_bool(args: &Value, key: &str) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn resolve_engine() -> Result<PathBuf> {
    engine::resolve_engine(None)
}

/// Dispatch a tools/call. Each arm mirrors the CLI command of the same name.
/// Shared by the MCP server and the HTTP API (`serve`).
pub fn call_tool(name: &str, args: &Value) -> Result<String> {
    // Validate the tool name before touching the engine: CI and headless
    // machines have no obscura binary, and "unknown tool" must be reported
    // as such there too.
    const KNOWN: &[&str] = &[
        "fetch",
        "scrape",
        "crawl",
        "map",
        "screenshot",
        "act",
        "pdf",
        "llms",
        "pack",
    ];
    if !KNOWN.contains(&name) {
        anyhow::bail!("unknown tool: {name}");
    }
    // `pack` is local file work: it needs no engine, so it runs before the
    // engine lookup (and works on machines without obscura).
    if name == "pack" {
        let dir = PathBuf::from(arg_str(args, "dir").context("pack: dir is required")?);
        reject_parent_dir(&dir, "pack: dir")?;
        if !dir.is_dir() {
            anyhow::bail!("pack: {} is not a directory", dir.display());
        }
        let out = match arg_str(args, "output") {
            Some(p) => PathBuf::from(p),
            None => dir.with_extension("zip"),
        };
        reject_parent_dir(&out, "pack: output")?;
        let (files, bytes) = crate::pack::pack(&crate::pack::PackArgs {
            dir: dir.clone(),
            out: out.clone(),
        })?;
        return Ok(format!("packed {files} files ({bytes} bytes) into {}", out.display()));
    }
    let timeout = args
        .get("timeout")
        .and_then(Value::as_u64)
        .filter(|v| *v > 0)
        .unwrap_or(45);
    let stealth = arg_bool(args, "stealth");
    let ua = arg_str(args, "user_agent");
    let proxy = arg_str(args, "proxy");
    let timezone = arg_str(args, "timezone");
    let engine = resolve_engine()?;

    match name {
        "fetch" => {
            let url = arg_str(args, "url").context("fetch: url is required")?;
            let format = arg_str(args, "format").unwrap_or_else(|| "markdown".into());
            let valid = [
                "markdown",
                "html",
                "text",
                "links",
                "assets",
                "original",
                "firecrawl-json",
            ];
            if !valid.contains(&format.as_str()) {
                anyhow::bail!("fetch: unsupported format {format}; valid: {}", valid.join(", "));
            }
            let wait_arg = args.get("wait").and_then(Value::as_u64);
            let markdown_ish = format == "markdown" || format == "firecrawl-json";
            let mut selector = arg_str(args, "selector");
            if arg_bool(args, "main_content") && selector.is_none() && markdown_ish {
                let probe = engine::fetch_eval(
                    &engine,
                    &url,
                    MAIN_CONTENT_PROBE_JS,
                    timeout,
                    stealth,
                    ua.as_deref(),
                    proxy.as_deref(),
                    timezone.as_deref(),
                )?;
                selector = pick_main_content_selector(probe.trim());
            }
            let mut body = if markdown_ish && wait_arg.is_none() {
                engine::fetch_markdown_auto(
                    &engine,
                    &url,
                    timeout,
                    stealth,
                    ua.as_deref(),
                    selector.as_deref(),
                    proxy.as_deref(),
                    timezone.as_deref(),
                    None,
                )?
            } else {
                engine::fetch_page(
                    &engine,
                    &url,
                    if format == "firecrawl-json" {
                        "markdown"
                    } else {
                        &format
                    },
                    timeout,
                    stealth,
                    ua.as_deref(),
                    selector.as_deref(),
                    wait_arg,
                    proxy.as_deref(),
                    timezone.as_deref(),
                    None,
                )?
            };
            if markdown_ish && !arg_bool(args, "raw") {
                let base = url::Url::parse(&url).context("fetch: url does not parse")?;
                body = cleanup_markdown(&body, &base);
            }
            if format == "firecrawl-json" {
                let envelope = firecrawl_envelope(&url, &body);
                return Ok(serde_json::to_string_pretty(&envelope)?);
            }
            Ok(body)
        }
        "scrape" => {
            let urls = args
                .get("urls")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if urls.is_empty() {
                anyhow::bail!("scrape: urls must be a non-empty array");
            }
            let format = arg_str(args, "format").unwrap_or_else(|| "markdown".into());
            let valid = ["markdown", "html", "text", "links", "firecrawl-json"];
            if !valid.contains(&format.as_str()) {
                anyhow::bail!("scrape: unsupported format {format}; valid: {}", valid.join(", "));
            }
            let mut envelopes: Vec<Value> = Vec::new();
            let mut out = String::new();
            for item in urls {
                let url = item.as_str().context("scrape: urls items must be strings")?;
                let markdown_ish = format == "markdown" || format == "firecrawl-json";
                let body = if markdown_ish {
                    engine::fetch_markdown_auto(
                        &engine,
                        url,
                        timeout,
                        stealth,
                        ua.as_deref(),
                        None,
                        proxy.as_deref(),
                        timezone.as_deref(),
                        None,
                    )?
                } else {
                    engine::fetch_page(
                        &engine,
                        url,
                        &format,
                        timeout,
                        stealth,
                        ua.as_deref(),
                        None,
                        args.get("wait").and_then(Value::as_u64),
                        proxy.as_deref(),
                        timezone.as_deref(),
                        None,
                    )?
                };
                if format == "firecrawl-json" {
                    envelopes.push(firecrawl_envelope(url, body.trim()));
                } else {
                    out.push_str(&format!("## {url}\n\n{}\n\n", body.trim()));
                }
            }
            if format == "firecrawl-json" {
                return Ok(serde_json::to_string_pretty(&Value::Array(envelopes))?);
            }
            Ok(out)
        }
        "crawl" => {
            let url = arg_str(args, "url").context("crawl: url is required")?;
            let out_dir = arg_str(args, "out_dir")
                .map(PathBuf::from)
                .unwrap_or_else(|| std::env::temp_dir().join("obscrawl-mcp-crawl"));
            reject_parent_dir(&out_dir, "crawl: out_dir")?;
            let include = arg_str(args, "include")
                .map(|p| regex::Regex::new(&p))
                .transpose()
                .map_err(|e| anyhow::anyhow!("crawl: bad include regex: {e}"))?;
            let exclude = arg_str(args, "exclude")
                .map(|p| regex::Regex::new(&p))
                .transpose()
                .map_err(|e| anyhow::anyhow!("crawl: bad exclude regex: {e}"))?;
            let sessions_pool = arg_str(args, "sessions_file")
                .map(PathBuf::from)
                .map(|p| {
                    let pool = load_sessions(&p)?;
                    Ok::<_, anyhow::Error>(Arc::new(SessionPool::new(pool)))
                })
                .transpose()?;
            let opts = CrawlOptions {
                limit: arg_usize(args, "limit").unwrap_or(20),
                max_depth: arg_usize(args, "max_depth").unwrap_or(2),
                concurrency: arg_usize(args, "concurrency").unwrap_or(6),
                delay_ms: 250,
                follow: arg_str(args, "follow"),
                sessions: sessions_pool,
                track_changes: !arg_bool(args, "no_track_changes"),
                include,
                exclude,
                entire_domain: arg_bool(args, "entire_domain"),
                stealth,
                timeout_secs: timeout,
                ignore_robots: arg_bool(args, "ignore_robots"),
                out_dir: out_dir.clone(),
                user_agent: ua.clone(),
                proxy: proxy.clone(),
                timezone: timezone.clone(),
                wait_secs: args.get("wait").and_then(Value::as_u64),
            };
            crawl::run(&engine, &url, &opts)?;
            Ok(format!(
                "crawl finished: files and index.json in {} (progress log on stderr)",
                out_dir.display()
            ))
        }
        "map" => {
            let url = arg_str(args, "url").context("map: url is required")?;
            let urls = map::collect(
                &engine,
                &map::MapArgs {
                    url,
                    limit: arg_usize(args, "limit").unwrap_or(500),
                    search: arg_str(args, "search"),
                    timeout_secs: timeout,
                },
            )?;
            Ok(if urls.is_empty() {
                "no urls found".to_string()
            } else {
                urls.join("\n")
            })
        }
        "screenshot" => {
            let url = arg_str(args, "url").context("screenshot: url is required")?;
            let output = arg_str(args, "output")
                .map(PathBuf::from)
                .unwrap_or_else(|| default_temp_path("png"));
            reject_parent_dir(&output, "screenshot: output")?;
            engine::screenshot(
                &engine,
                &url,
                &output,
                timeout,
                stealth,
                ua.as_deref(),
                proxy.as_deref(),
                timezone.as_deref(),
            )?;
            Ok(format!(
                "saved {} ({} bytes)",
                output.display(),
                std::fs::metadata(&output).map(|m| m.len()).unwrap_or(0)
            ))
        }
        "act" => {
            let url = arg_str(args, "url").context("act: url is required")?;
            let actions = args
                .get("actions")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if actions.is_empty() {
                anyhow::bail!("act: actions must be a non-empty array");
            }
            let mut actions: Vec<String> = actions
                .into_iter()
                .map(|v| v.as_str().map(str::to_string))
                .collect::<Option<_>>()
                .context("act: actions items must be strings")?;
            let screenshot = match arg_str(args, "screenshot") {
                Some(raw) => {
                    let png = PathBuf::from(raw);
                    reject_parent_dir(&png, "act: screenshot")?;
                    Some(png)
                }
                None => None,
            };
            if screenshot.is_none() && actions.iter().all(|a| !a.starts_with("wait:")) {
                actions.push("wait:250".into());
            }
            let result = run_act_tool(
                &engine,
                &url,
                &actions,
                screenshot.as_deref(),
                timeout,
                stealth,
                ua.as_deref(),
                proxy.as_deref(),
                timezone.as_deref(),
            )?;
            Ok(result)
        }
        "pdf" => {
            let url = arg_str(args, "url").context("pdf: url is required")?;
            let output = arg_str(args, "output")
                .map(PathBuf::from)
                .unwrap_or_else(|| default_temp_path("pdf"));
            reject_parent_dir(&output, "pdf: output")?;
            let (bytes, pages) = crate::cdp::pdf_via_cdp(
                &engine,
                &url,
                timeout,
                stealth,
                ua.as_deref(),
                proxy.as_deref(),
                timezone.as_deref(),
            )?;
            std::fs::write(&output, &bytes)
                .with_context(|| format!("writing {}", output.display()))?;
            Ok(format!(
                "saved {} ({} bytes{})",
                output.display(),
                bytes.len(),
                pages.map(|p| format!(", {p} pages")).unwrap_or_default()
            ))
        }
        "llms" => {
            let url = arg_str(args, "url").context("llms: url is required")?;
            let (text, _) = crate::llms::build(
                &engine,
                &crate::llms::LlmsArgs {
                    url,
                    limit: arg_usize(args, "limit").unwrap_or(20),
                    output: None,
                    timeout_secs: timeout,
                    stealth,
                    user_agent: ua.clone(),
                    proxy: proxy.clone(),
                    timezone: timezone.clone(),
                },
            )?;
            Ok(text)
        }
        other => anyhow::bail!("unknown tool: {other}"),
    }
}

fn run_act_tool(
    engine: &PathBuf,
    url: &str,
    actions: &[String],
    screenshot: Option<&std::path::Path>,
    timeout_secs: u64,
    stealth: bool,
    user_agent: Option<&str>,
    proxy: Option<&str>,
    timezone: Option<&str>,
) -> Result<String> {
    let js = act::compose_js(actions)?;
    let mut cmd = std::process::Command::new(engine);
    cmd.arg("fetch")
        .arg("--eval")
        .arg(&js)
        .arg("--quiet")
        .args(["--timeout", &timeout_secs.max(1).to_string()]);
    if stealth {
        cmd.arg("--stealth");
    }
    if let Some(ua) = user_agent {
        cmd.args(["--user-agent", ua]);
    }
    if let Some(proxy) = proxy {
        cmd.args(["--proxy", proxy]);
    }
    if let Some(tz) = timezone {
        cmd.env("OBSCURA_TIMEZONE", tz);
    }
    if let Some(png) = screenshot {
        cmd.arg("--screenshot").arg(png);
    }
    cmd.arg("--").arg(url);
    let captured = engine::run_captured(&mut cmd, engine::engine_timeout(timeout_secs))?;
    if !captured.status_ok {
        anyhow::bail!("act failed for {url}: {}", captured.stderr_tail.trim());
    }
    let result = captured.stdout.trim().to_string();
    let mut out = format!("actions: {}", actions.join(" -> "));
    out.push_str(&format!("\nresult: {result}"));
    if result == "{}" || result.is_empty() || result == "null" {
        out.push_str(
            "\nnote: the engine does not await promises — textual results of async actions \
             are unavailable; capture the post-action state with the screenshot argument",
        );
    }
    if let Some(png) = screenshot {
        let size = std::fs::metadata(png).map(|m| m.len()).unwrap_or(0);
        out.push_str(&format!("\nscreenshot: {} ({} bytes)", png.display(), size));
    }
    Ok(out)
}

fn default_temp_path(ext: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("obscrawl-{nanos}.{ext}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn initialize_echoes_protocol_version() {
        let msg = json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": { "protocolVersion": "2025-06-18", "capabilities": {} }
        });
        let resp = handle_message(&msg).expect("response");
        assert_eq!(resp["id"], 1);
        assert_eq!(resp["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(resp["result"]["serverInfo"]["name"], "obscrawl");
    }

    #[test]
    fn initialize_defaults_protocol_version() {
        let msg = json!({ "jsonrpc": "2.0", "id": "a", "method": "initialize", "params": {} });
        let resp = handle_message(&msg).expect("response");
        assert_eq!(resp["result"]["protocolVersion"], PROTOCOL_VERSION);
    }

    #[test]
    fn tools_list_exposes_all_tools() {
        let msg = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" });
        let resp = handle_message(&msg).expect("response");
        let tools = resp["result"]["tools"].as_array().expect("tools array");
        assert_eq!(tools.len(), 9);
        let names: Vec<_> = tools
            .iter()
            .map(|t| t["name"].as_str().unwrap_or_default())
            .collect();
        assert_eq!(
            names,
            ["fetch", "scrape", "crawl", "map", "screenshot", "act", "pdf", "llms", "pack"]
        );
        for tool in tools {
            assert_eq!(tool["inputSchema"]["type"], "object", "valid schema shape");
        }
    }

    #[test]
    fn unknown_tool_reports_is_error() {
        let msg = json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": { "name": "teleport", "arguments": {} }
        });
        let resp = handle_message(&msg).expect("response");
        assert_eq!(resp["result"]["isError"], true);
        assert!(resp["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .contains("unknown tool"));
    }

    #[test]
    fn pack_tool_zips_a_directory_without_engine() {
        let dir = std::env::temp_dir().join(format!("obscrawl-pack-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.md"), "# A").unwrap();
        std::fs::write(dir.join("index.json"), "{}").unwrap();
        let out = dir.with_extension("zip");
        let text = call_tool("pack", &json!({ "dir": dir.to_string_lossy() })).unwrap();
        assert!(text.contains("packed 2 files"), "{text}");
        assert!(out.exists());
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn pack_tool_rejects_parent_dirs() {
        let err = call_tool("pack", &json!({ "dir": "../outside" })).unwrap_err();
        assert!(format!("{err}").contains("parent-directory"));
    }

    #[test]
    fn unknown_method_is_protocol_error() {
        let msg = json!({ "jsonrpc": "2.0", "id": 4, "method": "wat/na" });
        let resp = handle_message(&msg).expect("response");
        assert_eq!(resp["error"]["code"], -32601);
    }

    #[test]
    fn notifications_get_no_response() {
        let msg = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        assert!(handle_message(&msg).is_none());
    }

    #[test]
    fn ping_pong() {
        let msg = json!({ "jsonrpc": "2.0", "id": 7, "method": "ping" });
        let resp = handle_message(&msg).expect("response");
        assert_eq!(resp["result"], json!({}));
    }
}
