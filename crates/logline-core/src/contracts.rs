use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    Read,
    Write,
    Network,
    Filesystem,
    Process,
    Wasm,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AuthLevel {
    Public,
    User,
    Admin,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TenantRequirement {
    Optional,
    Required,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum IdempotencyRequirement {
    None,
    Optional,
    Required,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Direct,
    PlanApply,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Budget {
    pub cpu_ms: u64,
    pub net_calls: u64,
    pub fs_writes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CliExpose {
    pub path: Vec<String>,
    #[serde(default = "stdin_optional")]
    pub stdin: String,
}

fn stdin_optional() -> String {
    "optional".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiExpose {
    #[serde(default = "post")]
    pub method: String,
    pub path: String,
}

fn post() -> String {
    "POST".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpExpose {
    pub tool: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Expose {
    pub cli: CliExpose,
    pub api: ApiExpose,
    pub mcp: McpExpose,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandContract {
    pub version: u64,
    pub id: String,
    pub dim: u16,
    pub summary: String,
    #[serde(default = "default_stability")]
    pub stability: String,

    pub handler: String,

    pub mode: Mode,
    pub auth: AuthLevel,
    pub tenant: TenantRequirement,
    pub idempotency: IdempotencyRequirement,
    pub effects: Vec<Effect>,
    pub budget: Budget,

    pub expose: Expose,

    pub input_schema: Json,
    pub output_schema: Json,

    #[serde(default)]
    pub examples: Vec<Json>,
}

fn default_stability() -> String {
    "experimental".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandIndex {
    pub version: u64,
    pub registry_version: String,
    pub commands: Vec<CommandContract>,
}
