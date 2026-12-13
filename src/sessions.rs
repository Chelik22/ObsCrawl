//! `obscrawl sessions` support: load a JSON pool of worker identities
//! (proxy, user-agent, timezone, storage-dir, stealth) for crawl/scrape/act.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{bail, Context, Result};
use serde::Deserialize;

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Session {
    /// Human label for logs; not used for routing.
    #[serde(default)]
    #[allow(dead_code)]
    pub name: String,
    #[serde(default)]
    pub proxy: Option<String>,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub timezone: Option<String>,
    #[serde(default)]
    pub storage_dir: Option<PathBuf>,
    #[serde(default)]
    pub stealth: bool,
}

#[derive(Debug)]
pub struct SessionPool {
    pool: Vec<Session>,
    next: AtomicUsize,
}

impl SessionPool {
    pub fn new(pool: Vec<Session>) -> Self {
        Self {
            pool,
            next: AtomicUsize::new(0),
        }
    }

    /// Round-robin: every call gets the next identity in the pool.
    pub fn next(&self) -> Session {
        let i = self.next.fetch_add(1, Ordering::Relaxed) % self.pool.len().max(1);
        self.pool[i].clone()
    }
}

/// Load a sessions file: a bare JSON array of session objects or
/// `{"sessions": [...]}`.
pub fn load_sessions(path: &Path) -> Result<Vec<Session>> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("reading sessions file {}", path.display()))?;
    let value: serde_json::Value =
        serde_json::from_str(&raw).with_context(|| format!("parsing {}", path.display()))?;
    let items = match &value {
        serde_json::Value::Array(items) => items.clone(),
        v @ serde_json::Value::Object(_) => v
            .get("sessions")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .context("sessions file: expected an array or {\"sessions\": [...]}")?,
        _ => bail!("sessions file: unexpected top-level value"),
    };
    let mut out = Vec::new();
    for (i, item) in items.iter().enumerate() {
        let session: Session = serde_json::from_value(item.clone())
            .with_context(|| format!("sessions[{}]: bad session object", i + 1))?;
        if session.proxy.is_none()
            && session.user_agent.is_none()
            && session.timezone.is_none()
            && session.storage_dir.is_none()
            && !session.stealth
        {
            bail!("sessions[{}]: empty session (set at least one field)", i + 1);
        }
        out.push(session);
    }
    if out.is_empty() {
        bail!("sessions file contains no sessions");
    }
    Ok(out)
}
