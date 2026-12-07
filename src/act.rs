//! `obscrawl act` — scripted in-page actions (click / scroll / wait / eval)
//! composed into one engine eval, with an optional screenshot of the result.
//!
//! Engine constraint: `obscura fetch --eval` does not await promises. Async
//! side effects (waits, post-click DOM updates) do run, but only synchronous
//! return values come back as text. So the action sequence mutates the live
//! page, and the visible outcome is captured by the same invocation's
//! `--screenshot` or reported as `done` / `error: ...` from the script.

use std::path::PathBuf;

use anyhow::Result;

use crate::engine;

pub struct ActArgs {
    pub url: String,
    pub actions: Vec<String>,
    pub screenshot: Option<PathBuf>,
    pub timeout_secs: u64,
    pub stealth: bool,
    pub user_agent: Option<String>,
    pub proxy: Option<String>,
    pub timezone: Option<String>,
}

/// Compose `--action` strings into one async JS snippet for `--eval`.
/// Actions run in order; the first failure short-circuits into an
/// `error: ...` return. Selectors are embedded as JSON string literals, so
/// quotes inside them stay safe.
pub fn compose_js(actions: &[String]) -> Result<String> {
    if actions.is_empty() {
        anyhow::bail!("act needs at least one --action");
    }
    let mut ops = String::new();
    for (i, action) in actions.iter().enumerate() {
        let (verb, arg) = action.split_once(':').ok_or_else(|| anyhow::anyhow!(
            "action {} ({action:?}) must be `verb:value` — one of click:<css>, scroll:<px|bottom>, wait:<ms>, eval:<js>",
            i + 1
        ))?;
        let verb = verb.trim();
        let arg = arg.trim();
        match verb {
            "click" => {
                if arg.is_empty() {
                    anyhow::bail!("action {}: click needs a CSS selector", i + 1);
                }
                let sel = serde_json::to_string(arg).expect("json string literal");
                ops.push_str(&format!(
                    "{{ const el = document.querySelector({sel}); if (!el) throw new Error('click: selector not found ' + {sel}); el.click(); }};\n"
                ));
            }
            "scroll" => {
                if arg == "bottom" {
                    ops.push_str("window.scrollTo(0, document.body.scrollHeight);\n");
                } else {
                    let px: u64 = arg.parse().map_err(|_| {
                        anyhow::anyhow!("action {}: scroll wants <px> or `bottom`, got {arg:?}", i + 1)
                    })?;
                    ops.push_str(&format!("window.scrollTo(0, {px});\n"));
                }
            }
            "wait" => {
                let ms: u64 = arg.parse().map_err(|_| {
                    anyhow::anyhow!("action {}: wait wants milliseconds, got {arg:?}", i + 1)
                })?;
                ops.push_str(&format!(
                    "await new Promise(r => setTimeout(r, {ms}));\n"
                ));
            }
            "eval" => {
                if arg.is_empty() {
                    anyhow::bail!("action {}: eval needs a JS expression", i + 1);
                }
                ops.push_str(arg);
                ops.push('\n');
            }
            other => anyhow::bail!(
                "action {}: unknown verb `{other}` — use click:<css>, scroll:<px|bottom>, wait:<ms>, eval:<js>",
                i + 1
            ),
        }
    }
    Ok(format!(
        "(async () => {{ try {{\n{ops}\nreturn 'done'; }} catch (e) {{ return 'error: ' + e.message; }} }})()"
    ))
}

pub fn run(engine: &PathBuf, args: &ActArgs) -> Result<()> {
    if args.actions.is_empty() && args.screenshot.is_none() {
        anyhow::bail!("act needs at least one --action or --screenshot <file>");
    }
    for action in &args.actions {
        eprintln!("[act] {action}");
    }

    let stdout = if args.actions.is_empty() {
        // Screenshot-only: no eval round-trip needed.
        engine::screenshot(
            engine,
            &args.url,
            args.screenshot.as_ref().expect("checked above"),
            args.timeout_secs,
            args.stealth,
            args.user_agent.as_deref(),
            args.proxy.as_deref(),
            args.timezone.as_deref(),
        )?
    } else {
        let js = compose_js(&args.actions)?;
        let mut cmd = std::process::Command::new(engine);
        cmd.arg("fetch")
            .arg("--eval")
            .arg(&js)
            .arg("--quiet")
            .args(["--timeout", &args.timeout_secs.max(1).to_string()]);
        if args.stealth {
            cmd.arg("--stealth");
        }
        if let Some(ua) = args.user_agent.as_deref() {
            cmd.args(["--user-agent", ua]);
        }
        if let Some(proxy) = args.proxy.as_deref() {
            cmd.args(["--proxy", proxy]);
        }
        if let Some(tz) = args.timezone.as_deref() {
            cmd.env("OBSCURA_TIMEZONE", tz);
        }
        if let Some(png) = &args.screenshot {
            cmd.arg("--screenshot").arg(png);
        }
        cmd.arg("--").arg(&args.url);
        let captured = engine::run_captured(&mut cmd, engine::engine_timeout(args.timeout_secs))?;
        if !captured.status_ok {
            anyhow::bail!(
                "obscura act failed for {}: {}",
                args.url,
                captured.stderr_tail.trim()
            );
        }
        captured.stdout
    };

    let result = stdout.trim();
    if result == "{}" || result.is_empty() || result == "null" {
        eprintln!(
            "[act] the engine does not await promises; textual results of async actions are \
             unavailable — use --screenshot <file> to capture the post-action page state"
        );
    } else {
        println!("{result}");
    }
    if let Some(png) = &args.screenshot {
        eprintln!("saved {}", png.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_runs_actions_in_order() {
        let js = compose_js(&[
            "click:.pager .next a".into(),
            "wait:1500".into(),
            "scroll:bottom".into(),
            "scroll:300".into(),
            "eval:document.title".into(),
        ])
        .expect("compose");
        let click = js.find("document.querySelector(\".pager .next a\")").expect("click first");
        let wait = js.find("setTimeout(r, 1500)").expect("wait");
        let bottom = js.find("document.body.scrollHeight").expect("scroll bottom");
        let px = js.find("window.scrollTo(0, 300)").expect("scroll px");
        let eval = js.find("document.title").expect("eval");
        assert!(click < wait && wait < bottom && bottom < px && px < eval, "order kept");
        assert!(js.starts_with("(async () => {"), "iife wrapper");
        assert!(js.contains("return 'done';"), "done marker");
    }

    #[test]
    fn compose_embeds_selector_as_json_literal() {
        let js = compose_js(&["click:.quote[author=\"Einstein\"]".into()]).expect("compose");
        // serde_json escapes the inner quotes, so the generated JS stays
        // a valid single-argument selector string.
        assert!(js.contains("\\\"Einstein\\\""), "inner quotes escaped: {js}");
    }

    #[test]
    fn compose_rejects_unknown_and_malformed() {
        assert!(compose_js(&["hover:.x".into()]).is_err(), "unknown verb");
        assert!(compose_js(&["click".into()]).is_err(), "missing colon");
        assert!(compose_js(&["scroll:lots".into()]).is_err(), "bad px");
        assert!(compose_js(&["wait:x".into()]).is_err(), "bad ms");
        assert!(compose_js(&[]).is_err(), "empty");
    }
}
