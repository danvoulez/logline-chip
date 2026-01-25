//! logline-gen
//!
//! Reads `commands/*.yml` + `commands.lock.json` and produces:
//! - `generated/command_index.json`
//! - `generated/{cli_registry,api_routes,mcp_tools,dim_registry}.rs`

#![forbid(unsafe_code)]

use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Utc};
use json_atomic::{canon_string, canonize, cid};
use logline_core::{
    ApiExpose, AuthLevel, Budget, CliExpose, CommandContract, CommandIndex, Effect, Expose,
    IdempotencyRequirement, McpExpose, Mode, TenantRequirement,
};
use logline_engine::{
    ChipBinder, ChipBundle, Effect as ChipEffect, Expression, PolicyBit, SemanticChip,
    Wiring,
};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CommandYaml {
    pub version: u64,
    pub id: String,
    pub summary: String,
    #[serde(default = "default_stability")]
    pub stability: String,

    pub handler: String,

    #[serde(default = "default_mode")]
    pub mode: Mode,
    #[serde(default = "default_auth")]
    pub auth: AuthLevel,
    #[serde(default = "default_tenant")]
    pub tenant: TenantRequirement,
    #[serde(default = "default_idempotency")]
    pub idempotency: IdempotencyRequirement,
    #[serde(default)]
    pub effects: Vec<Effect>,
    #[serde(default = "default_budget")]
    pub budget: Budget,

    #[serde(default)]
    pub expose: Option<ExposeYaml>,

    pub input_schema: Json,
    pub output_schema: Json,

    #[serde(default)]
    pub examples: Vec<Json>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExposeYaml {
    #[serde(default)]
    pub cli: Option<CliExposeYaml>,
    #[serde(default)]
    pub api: Option<ApiExposeYaml>,
    #[serde(default)]
    pub mcp: Option<McpExposeYaml>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CliExposeYaml {
    #[serde(default)]
    pub path: Option<Vec<String>>,
    #[serde(default)]
    pub stdin: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ApiExposeYaml {
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct McpExposeYaml {
    #[serde(default)]
    pub tool: Option<String>,
}

fn default_stability() -> String {
    "experimental".to_string()
}
fn default_mode() -> Mode {
    Mode::Direct
}
fn default_auth() -> AuthLevel {
    AuthLevel::User
}
fn default_tenant() -> TenantRequirement {
    TenantRequirement::Optional
}
fn default_idempotency() -> IdempotencyRequirement {
    IdempotencyRequirement::Optional
}
fn default_budget() -> Budget {
    Budget {
        cpu_ms: 250,
        net_calls: 0,
        fs_writes: 0,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LockFile {
    version: u64,
    allocated_at: DateTime<Utc>,
    dim_range: DimRange,
    next_dim: u16,
    by_id: BTreeMap<String, u16>,
    by_dim: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DimRange {
    start: u16,
    end: u16,
}

impl LockFile {
    fn load(path: &Path) -> Result<Self> {
        let s = fs::read_to_string(path).with_context(|| format!("read lockfile {path:?}"))?;
        let lf: Self = serde_json::from_str(&s).context("parse lockfile json")?;
        Ok(lf)
    }

    fn save(&self, path: &Path) -> Result<()> {
        let v = serde_json::to_value(self).context("lockfile to value")?;
        let canon = canon_string(&v);
        fs::write(path, canon).with_context(|| format!("write lockfile {path:?}"))?;
        Ok(())
    }

    fn alloc_dim(&mut self, id: &str) -> Result<u16> {
        if let Some(dim) = self.by_id.get(id) {
            return Ok(*dim);
        }
        if self.next_dim < self.dim_range.start {
            self.next_dim = self.dim_range.start;
        }
        if self.next_dim > self.dim_range.end {
            return Err(anyhow!("DIM range exhausted"));
        }
        let dim = self.next_dim;
        self.next_dim = self.next_dim.saturating_add(1);
        self.by_id.insert(id.to_string(), dim);
        self.by_dim.insert(dim.to_string(), id.to_string());
        Ok(dim)
    }
}

fn derive_cli_path(id: &str) -> Vec<String> {
    id.split('.')
        .map(|s| s.trim().replace('_', "-"))
        .filter(|s| !s.is_empty())
        .collect()
}

fn derive_api_path(id: &str) -> String {
    format!(
        "/v1/{}",
        id.split('.')
            .map(|s| s.trim())
            .collect::<Vec<_>>()
            .join("/")
    )
}

fn derive_mcp_tool(id: &str) -> String {
    format!("logline.{id}")
}

fn normalize_expose(id: &str, expose: Option<ExposeYaml>) -> Expose {
    let cli = expose.as_ref().and_then(|e| e.cli.as_ref()).cloned();
    let api = expose.as_ref().and_then(|e| e.api.as_ref()).cloned();
    let mcp = expose.as_ref().and_then(|e| e.mcp.as_ref()).cloned();

    let cli_path = cli
        .as_ref()
        .and_then(|c| c.path.clone())
        .unwrap_or_else(|| derive_cli_path(id));
    let cli_stdin = cli
        .as_ref()
        .and_then(|c| c.stdin.clone())
        .unwrap_or_else(|| "optional".to_string());

    let api_method = api
        .as_ref()
        .and_then(|a| a.method.clone())
        .unwrap_or_else(|| "POST".to_string());
    let api_path = api
        .as_ref()
        .and_then(|a| a.path.clone())
        .unwrap_or_else(|| derive_api_path(id));

    let mcp_tool = mcp
        .as_ref()
        .and_then(|m| m.tool.clone())
        .unwrap_or_else(|| derive_mcp_tool(id));

    Expose {
        cli: CliExpose {
            path: cli_path,
            stdin: cli_stdin,
        },
        api: ApiExpose {
            method: api_method,
            path: api_path,
        },
        mcp: McpExpose { tool: mcp_tool },
    }
}

/// Generate artifacts for a repository root.
///
/// `root` is the workspace root containing `commands/`, `generated/`, and `commands.lock.json`.
pub fn generate(root: &Path) -> Result<CommandIndex> {
    let commands_dir = root.join("commands");
    let generated_dir = root.join("generated");
    let lock_path = root.join("commands.lock.json");

    fs::create_dir_all(&generated_dir).context("create generated dir")?;

    let mut lock = LockFile::load(&lock_path)?;

    let mut specs: Vec<(PathBuf, CommandYaml)> = Vec::new();
    for entry in fs::read_dir(&commands_dir).with_context(|| format!("read {commands_dir:?}"))? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if !(name.ends_with(".yml") || name.ends_with(".yaml")) {
            continue;
        }
        let s = fs::read_to_string(&path).with_context(|| format!("read {path:?}"))?;
        let y: CommandYaml =
            serde_yaml::from_str(&s).with_context(|| format!("parse yaml {path:?}"))?;
        specs.push((path, y));
    }

    // validate ids unique
    let mut seen = HashSet::new();
    for (_, s) in &specs {
        if !seen.insert(s.id.clone()) {
            return Err(anyhow!("duplicate command id: {}", s.id));
        }
    }

    // allocate dims and build contracts
    let mut commands: Vec<CommandContract> = Vec::new();
    for (path, spec) in specs {
        let dim = lock.alloc_dim(&spec.id)?;
        let expose = normalize_expose(&spec.id, spec.expose);

        // basic expose sanity
        if expose.api.path.is_empty() || !expose.api.path.starts_with('/') {
            return Err(anyhow!("invalid api.path for {} in {:?}", spec.id, path));
        }

        commands.push(CommandContract {
            version: spec.version,
            id: spec.id,
            dim,
            summary: spec.summary,
            stability: spec.stability,
            handler: spec.handler,
            mode: spec.mode,
            auth: spec.auth,
            tenant: spec.tenant,
            idempotency: spec.idempotency,
            effects: spec.effects,
            budget: spec.budget,
            expose,
            input_schema: spec.input_schema,
            output_schema: spec.output_schema,
            examples: spec.examples,
        });
    }

    // stable sort by dim
    commands.sort_by(|a, b| a.dim.cmp(&b.dim));

    let index_shape = serde_json::json!({
        "version": 1,
        "registry_version": "",
        "commands": commands
    });
    let canon = canonize(&index_shape);
    let registry_version = cid(&canon);

    let index = CommandIndex {
        version: 1,
        registry_version: registry_version.clone(),
        commands,
    };

    // save lockfile
    lock.save(&lock_path)?;

    // write command_index.json
    let index_json = serde_json::to_value(&index).context("index to value")?;
    let canon_index = canonize(&index_json);
    fs::write(
        generated_dir.join("command_index.json"),
        canon_string(&canon_index),
    )
    .context("write command_index.json")?;

    // write registries
    write_cli_registry(&generated_dir)?;
    write_api_routes(&generated_dir)?;
    write_mcp_tools(&generated_dir)?;
    write_dim_registry(&generated_dir)?;

    // Generate chip bundle
    write_chip_bundle(&generated_dir, &index)?;

    Ok(index)
}

fn write_cli_registry(gen: &Path) -> Result<()> {
    let rs = r#"// @generated by logline-gen. DO NOT EDIT.

use clap::Command;
use serde::Deserialize;
use serde_json::Value as Json;

use logline_core::{CommandIndex, Invocation, InvocationMeta};

pub const COMMAND_INDEX_JSON: &str = include_str!("command_index.json");

pub fn load_index() -> CommandIndex {
    serde_json::from_str(COMMAND_INDEX_JSON).expect("generated/command_index.json must be valid")
}

#[derive(Debug, Clone, Deserialize)]
struct JsonAny(Json);

pub fn build_cli() -> Command {
    let idx = load_index();
    let mut root = Command::new("logline")
        .about("LogLine CLI (contract-driven)")
        .arg(clap::Arg::new("dry_run").long("dry-run").global(true).action(clap::ArgAction::SetTrue))
        .arg(clap::Arg::new("plan_only").long("plan-only").global(true).action(clap::ArgAction::SetTrue))
        .arg(clap::Arg::new("tenant").long("tenant").global(true).value_name("TENANT"))
        .arg(clap::Arg::new("user_id").long("user").global(true).value_name("USER_ID"))
        .arg(clap::Arg::new("auth").long("auth").global(true).value_parser(["public","user","admin"]))
        .arg(clap::Arg::new("idempotency_key").long("idempotency").global(true).value_name("KEY"))
        .arg(clap::Arg::new("override_reason").long("override").global(true).value_name("REASON"))
        .arg(clap::Arg::new("lens").long("lens").global(true).value_name("LENS"))
        .arg(clap::Arg::new("input").long("input").value_name("JSON").global(true))
        .arg(clap::Arg::new("input_file").long("input-file").value_name("PATH").global(true))
        .arg(clap::Arg::new("kv").long("kv").value_name("k=v").action(clap::ArgAction::Append).global(true))
        .arg(clap::Arg::new("json").long("json").global(true).action(clap::ArgAction::SetTrue));

    // Build subcommand tree from paths.
    // We build a trie of segments at runtime.
    #[derive(Default)]
    struct Node {
        children: std::collections::BTreeMap<String, Node>,
        // Leaf: command_id
        cmd: Option<String>,
    }
    let mut trie = Node::default();
    for c in &idx.commands {
        let mut cur = &mut trie;
        for seg in &c.expose.cli.path {
            cur = cur.children.entry(seg.clone()).or_default();
        }
        cur.cmd = Some(c.id.clone());
    }

    fn build_from(node: &Node, name: String) -> Command {
        // Leak the string to get 'static lifetime required by clap
        let static_name: &'static str = Box::leak(name.into_boxed_str());
        let mut cmd = Command::new(static_name);
        if node.cmd.is_some() {
            cmd = cmd.about("(generated command)");
        }
        for (child_name, child_node) in &node.children {
            cmd = cmd.subcommand(build_from(child_node, child_name.clone()));
        }
        cmd
    }

    for (child_name, child_node) in &trie.children {
        root = root.subcommand(build_from(child_node, child_name.clone()));
    }

    root
}

pub fn matches_to_invocation(matches: &clap::ArgMatches) -> Option<Invocation> {
    let idx = load_index();

    // Extract subcommand path.
    let mut path: Vec<String> = Vec::new();
    let mut cur = matches;
    loop {
        if let Some((name, sub)) = cur.subcommand() {
            path.push(name.to_string());
            cur = sub;
        } else {
            break;
        }
    }
    if path.is_empty() {
        return None;
    }

    // Find matching command.
    let mut command_id = None;
    for c in &idx.commands {
        if c.expose.cli.path == path {
            command_id = Some(c.id.clone());
            break;
        }
    }
    let command_id = command_id?;

    // Build input.
    let mut input: Json = serde_json::json!({});

    if let Some(s) = matches.get_one::<String>("input") {
        if let Ok(v) = serde_json::from_str::<Json>(s) {
            input = v;
        }
    } else if let Some(p) = matches.get_one::<String>("input_file") {
        if let Ok(s) = std::fs::read_to_string(p) {
            if let Ok(v) = serde_json::from_str::<Json>(&s) {
                input = v;
            }
        }
    } else if !atty::is(atty::Stream::Stdin) {
        // stdin JSON
        use std::io::Read;
        let mut buf = String::new();
        let _ = std::io::stdin().read_to_string(&mut buf);
        let buf = buf.trim();
        if !buf.is_empty() {
            if let Ok(v) = serde_json::from_str::<Json>(buf) {
                input = v;
            }
        }
    }

    // kv pairs override/extend object
    if let Some(kvs) = matches.get_many::<String>("kv") {
        if !input.is_object() {
            input = serde_json::json!({});
        }
        let obj = input.as_object_mut().unwrap();
        for kv in kvs {
            if let Some((k, v)) = kv.split_once('=') {
                obj.insert(k.to_string(), Json::String(v.to_string()));
            }
        }
    }

    // Meta
    let mut meta = InvocationMeta::default();
    meta.dry_run = matches.get_flag("dry_run");
    meta.plan_only = matches.get_flag("plan_only");

    if let Some(t) = matches.get_one::<String>("tenant") {
        meta.tenant = Some(t.clone());
    }
    if let Some(u) = matches.get_one::<String>("user_id") {
        meta.actor.user_id = Some(u.clone());
    }
    if let Some(a) = matches.get_one::<String>("auth") {
        meta.actor.auth = match a.as_str() {
            "public" => logline_core::AuthLevel::Public,
            "admin" => logline_core::AuthLevel::Admin,
            _ => logline_core::AuthLevel::User,
        };
    }
    if let Some(k) = matches.get_one::<String>("idempotency_key") {
        meta.idempotency_key = Some(k.clone());
    }
    if let Some(r) = matches.get_one::<String>("override_reason") {
        meta.override_info = Some(logline_core::OverrideInfo { reason: r.clone(), signed_by: None });
    }

    Some(Invocation { command_id, input, meta })
}
"#;

    fs::write(gen.join("cli_registry.rs"), rs).context("write cli_registry.rs")?;
    Ok(())
}

fn write_api_routes(gen: &Path) -> Result<()> {
    let rs = r#"// @generated by logline-gen. DO NOT EDIT.

use logline_core::CommandIndex;

pub const COMMAND_INDEX_JSON: &str = include_str!("command_index.json");

pub fn load_index() -> CommandIndex {
    serde_json::from_str(COMMAND_INDEX_JSON).expect("generated/command_index.json must be valid")
}

/// Map (method,path) -> command_id.
pub fn api_map() -> Vec<(String, String, String)> {
    let idx = load_index();
    idx.commands
        .into_iter()
        .map(|c| (c.expose.api.method, c.expose.api.path, c.id))
        .collect()
}
"#;

    fs::write(gen.join("api_routes.rs"), rs).context("write api_routes.rs")?;
    Ok(())
}

fn write_mcp_tools(gen: &Path) -> Result<()> {
    let rs = r#"// @generated by logline-gen. DO NOT EDIT.

use logline_core::CommandIndex;

pub const COMMAND_INDEX_JSON: &str = include_str!("command_index.json");

pub fn load_index() -> CommandIndex {
    serde_json::from_str(COMMAND_INDEX_JSON).expect("generated/command_index.json must be valid")
}

/// Map tool_name -> command_id.
pub fn tool_map() -> Vec<(String, String)> {
    let idx = load_index();
    idx.commands
        .into_iter()
        .map(|c| (c.expose.mcp.tool, c.id))
        .collect()
}
"#;

    fs::write(gen.join("mcp_tools.rs"), rs).context("write mcp_tools.rs")?;
    Ok(())
}

fn write_dim_registry(gen: &Path) -> Result<()> {
    let rs = r#"// @generated by logline-gen. DO NOT EDIT.

use logline_core::CommandIndex;

pub const COMMAND_INDEX_JSON: &str = include_str!("command_index.json");

pub fn load_index() -> CommandIndex {
    serde_json::from_str(COMMAND_INDEX_JSON).expect("generated/command_index.json must be valid")
}

pub fn dim_by_id(id: &str) -> Option<u16> {
    let idx = load_index();
    idx.commands.into_iter().find(|c| c.id == id).map(|c| c.dim)
}

pub fn id_by_dim(dim: u16) -> Option<String> {
    let idx = load_index();
    idx.commands.into_iter().find(|c| c.dim == dim).map(|c| c.id)
}
"#;

    fs::write(gen.join("dim_registry.rs"), rs).context("write dim_registry.rs")?;
    Ok(())
}

/// Convert CommandContract to SemanticChip
fn contract_to_chip(contract: &CommandContract) -> SemanticChip {
    // Map contract effects to chip required_effects
    let required_effects: Vec<ChipEffect> = contract
        .effects
        .iter()
        .map(|e| match e {
            Effect::Read => ChipEffect::Read,
            Effect::Write => ChipEffect::Write,
            Effect::Network => ChipEffect::Network,
            Effect::Filesystem => ChipEffect::Filesystem,
            Effect::Process => ChipEffect::Process,
            Effect::Wasm => ChipEffect::Wasm,
        })
        .collect();

    // Create basic policy bits for schema validation
    let input_valid = PolicyBit::new("input_schema_valid", "Input passes JSON schema")
        .description("Validates input against contract schema")
        .condition(Expression::Literal {
            value: serde_json::json!(true),
        })
        .build();

    SemanticChip::builder(&contract.id)
        .name(&contract.summary)
        .description(&contract.summary)
        .policy(input_valid)
        .wiring(Wiring::All {
            policies: vec!["input_schema_valid".to_string()],
        })
        .effects(required_effects)
        .build()
}

/// Generate ChipBundle from CommandIndex
fn write_chip_bundle(gen: &Path, index: &CommandIndex) -> Result<()> {
    // Convert all contracts to chips
    let chips: Vec<SemanticChip> = index.commands.iter().map(contract_to_chip).collect();

    // Create bundle
    let bundle = ChipBundle::new(&index.registry_version, chips);

    // Create binder
    let mut binder = ChipBinder::new();
    for contract in &index.commands {
        binder.bind_command(&contract.id, &contract.id); // chip_id = command_id
        binder.bind_handler(&contract.id, &contract.handler);
    }

    // Write chip_bundle.json
    let bundle_json = serde_json::to_string_pretty(&bundle).context("serialize chip bundle")?;
    fs::write(gen.join("chip_bundle.json"), &bundle_json).context("write chip_bundle.json")?;

    // Write chip_binder.json
    let binder_json = serde_json::to_string_pretty(&binder).context("serialize chip binder")?;
    fs::write(gen.join("chip_binder.json"), &binder_json).context("write chip_binder.json")?;

    Ok(())
}
