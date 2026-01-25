use anyhow::{anyhow, Result};
use serde_json::Value as Json;

use crate::engine::EngineCtx;
use logline_core::Mode;

pub mod demo;
pub mod ledger;
pub mod tdln;

pub enum Handler {
    Direct(fn(&EngineCtx, &Json) -> Result<Json>),
    PlanApply {
        plan: fn(&EngineCtx, &Json) -> Result<Json>,
        apply: fn(&EngineCtx, &Json, &Json) -> Result<Json>,
    },
}

impl Handler {
    pub fn mode(&self) -> Mode {
        match self {
            Handler::Direct(_) => Mode::Direct,
            Handler::PlanApply { .. } => Mode::PlanApply,
        }
    }
}

pub fn handler_by_name(name: &str) -> Result<Handler> {
    match name {
        "demo_ping" => Ok(Handler::Direct(demo::demo_ping)),
        "ledger_append" => Ok(Handler::PlanApply {
            plan: ledger::ledger_append_plan,
            apply: ledger::ledger_append_apply,
        }),
        "tdln_translate" => Ok(Handler::Direct(tdln::tdln_translate)),
        other => Err(anyhow!("unknown handler: {other}")),
    }
}
