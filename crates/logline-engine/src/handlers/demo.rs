use anyhow::Result;
use serde_json::Value as Json;

use crate::engine::EngineCtx;

pub fn demo_ping(_ctx: &EngineCtx, input: &Json) -> Result<Json> {
    let msg = input
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("ping");
    Ok(serde_json::json!({"ok": true, "echo": msg}))
}
