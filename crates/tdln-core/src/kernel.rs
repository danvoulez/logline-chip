use crate::{eval_semantic_unit, SemanticUnit};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplianceReport {
    pub ok: bool,
    pub policy_results: Json,
}

pub struct TDLNKernel;

impl TDLNKernel {
    pub fn evaluate(unit: &SemanticUnit, context: &Json) -> ComplianceReport {
        let res = eval_semantic_unit(unit, context);
        let mut ok = true;
        if let Some(obj) = res.as_object() {
            for (_k, v) in obj {
                if v.as_bool() == Some(false) {
                    ok = false;
                    break;
                }
            }
        }
        ComplianceReport {
            ok,
            policy_results: res,
        }
    }
}
