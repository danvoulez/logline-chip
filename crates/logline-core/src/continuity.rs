use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextFrame {
    pub trace_id: String,
    pub invocation_id: String,
    pub law_version: String,
    pub registry_version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_lens: Option<String>,
    #[serde(default)]
    pub caps_summary: Json,
}
