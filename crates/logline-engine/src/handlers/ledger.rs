use anyhow::{Context, Result};
use chrono::Utc;
use serde_json::Value as Json;
use std::fs;
use std::io::Write;

use crate::engine::EngineCtx;
use json_atomic::{canon_string, canonize, cid};

pub fn ledger_append_plan(ctx: &EngineCtx, input: &Json) -> Result<Json> {
    let entry = input
        .get("entry")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));

    let entry_canon = canonize(&entry);
    let entry_cid = cid(&entry_canon);
    let ledger_file = ctx.ledger_file.to_string_lossy().to_string();

    Ok(serde_json::json!({
        "ledger_file": ledger_file,
        "entry": entry_canon,
        "entry_cid": entry_cid,
        "planned_at": Utc::now().to_rfc3339()
    }))
}

pub fn ledger_append_apply(ctx: &EngineCtx, _input: &Json, plan: &Json) -> Result<Json> {
    let default_path = ctx.ledger_file.to_string_lossy().to_string();
    let ledger_file = plan
        .get("ledger_file")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or(default_path);

    let entry = plan
        .get("entry")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));
    let entry_cid = plan
        .get("entry_cid")
        .and_then(|v| v.as_str())
        .unwrap_or("sha256:UNKNOWN")
        .to_string();

    // Dry-run / plan-only must not touch disk.
    if ctx.invocation.meta.dry_run || ctx.invocation.meta.plan_only {
        return Ok(serde_json::json!({
            "ok": true,
            "entry_cid": entry_cid,
            "ledger_file": ledger_file
        }));
    }

    fs::create_dir_all(ctx.ledger_file.parent().unwrap_or(ctx.root.as_path()))
        .context("create ledger dir")?;

    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&ledger_file)
        .with_context(|| format!("open ledger file {ledger_file}"))?;

    let record = serde_json::json!({
        "ts": Utc::now().to_rfc3339(),
        "tenant": ctx.invocation.meta.tenant.clone(),
        "idempotency_key": ctx.invocation.meta.idempotency_key.clone(),
        "entry_cid": entry_cid,
        "entry": entry
    });
    let line = canon_string(&record);
    writeln!(f, "{line}").context("append ledger")?;

    Ok(serde_json::json!({
        "ok": true,
        "entry_cid": entry_cid,
        "ledger_file": ledger_file
    }))
}
