use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use uuid::Uuid;

use crate::contracts::AuthLevel;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Actor {
    pub auth: AuthLevel,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
}

impl Default for Actor {
    fn default() -> Self {
        Self {
            auth: AuthLevel::Public,
            user_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverrideInfo {
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signed_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InvocationMeta {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace_id: Option<String>,
    #[serde(default)]
    pub actor: Actor,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tenant: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lens: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idempotency_key: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub plan_only: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub override_info: Option<OverrideInfo>,
    /// Chip execution mode: conservative, dev, ci, ship, danger_all
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Invocation {
    pub command_id: String,
    pub input: Json,
    #[serde(default)]
    pub meta: InvocationMeta,
}

impl Invocation {
    pub fn new(command_id: impl Into<String>, input: Json) -> Self {
        Self {
            command_id: command_id.into(),
            input,
            meta: InvocationMeta::default(),
        }
    }

    pub fn new_id() -> String {
        Uuid::new_v4().to_string()
    }
}
