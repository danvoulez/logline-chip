//! Semantic Chip: The atomic unit of LogLine computation
//!
//! This module implements the "Chip as Code" paradigm where:
//! - PolicyBit is the semantic transistor (context → {0,1})
//! - SemanticChip is the compilable policy graph
//! - ChipMode is the capability configuration (enabled lines)
//! - ChipTelemetry is the execution receipt

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

// =============================================================================
// Expression AST (TDLN Core Compatible)
// =============================================================================

/// Operators for expressions
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Operator {
    // Binary
    And,
    Or,
    Eq,
    Neq,
    Gt,
    Lt,
    Gte,
    Lte,
    In,
    // Unary
    Not,
    Exists,
}

/// Expression AST node
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Expression {
    /// Binary operation: left op right
    Binary {
        operator: Operator,
        left: Box<Expression>,
        right: Box<Expression>,
    },

    /// Unary operation: op argument
    Unary {
        operator: Operator,
        argument: Box<Expression>,
    },

    /// Context reference: path into the input
    ContextRef {
        path: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        fallback: Option<serde_json::Value>,
    },

    /// Literal value
    Literal { value: serde_json::Value },

    /// Function call
    FunctionCall {
        function: String,
        arguments: Vec<Expression>,
    },

    /// Conditional: if test then consequent else alternate
    Conditional {
        test: Box<Expression>,
        consequent: Box<Expression>,
        alternate: Box<Expression>,
    },
}

// =============================================================================
// Policy Bit: The Semantic Transistor
// =============================================================================

/// The atomic unit of semantic computation.
///
/// A Policy Bit is like a transistor in silicon:
/// - Takes context as input
/// - Produces a binary decision (Allow/Deny)
/// - Has a fallback if evaluation fails
/// - Has a canonical hash for identity
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyBit {
    /// Unique identifier
    pub id: String,

    /// Human-readable name
    pub name: String,

    /// Description of what this policy checks
    pub description: String,

    /// The condition expression (TDLN Core AST)
    pub condition: Expression,

    /// Default decision if evaluation fails
    pub fallback: Decision,

    /// Required fields in context (paths that MUST exist for valid evaluation)
    /// If any required field is missing, result is Doubt (not Deny)
    #[serde(default)]
    pub required_fields: Vec<Vec<String>>,

    /// Canonical hash of this policy bit
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
}

impl PolicyBit {
    /// Check if all required fields are present in context
    /// Returns list of missing field paths
    pub fn check_required_fields(&self, context: &serde_json::Value) -> Vec<Vec<String>> {
        let mut missing = Vec::new();

        for path in &self.required_fields {
            let mut current = context;
            let mut found = true;

            for key in path {
                match current.get(key) {
                    Some(v) if !v.is_null() => current = v,
                    _ => {
                        found = false;
                        break;
                    }
                }
            }

            if !found {
                missing.push(path.clone());
            }
        }

        missing
    }
}

/// The three possible decisions
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    Allow,
    #[default]
    Deny,
    Doubt,
}

// =============================================================================
// Wiring: How Policy Bits are Composed
// =============================================================================

/// How policy bits are wired together
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Wiring {
    /// All must be Allow (AND gate)
    All { policies: Vec<String> },

    /// Any must be Allow (OR gate)
    Any { policies: Vec<String> },

    /// Sequential evaluation with short-circuit
    Sequential { policies: Vec<String> },

    /// Majority voting (>50% Allow)
    Majority { policies: Vec<String> },

    /// Weighted combination
    Weighted {
        policies: Vec<String>,
        weights: Vec<f64>,
        threshold: f64,
    },

    /// Custom graph with explicit edges
    Graph {
        nodes: Vec<String>,
        edges: Vec<(String, String)>,
        aggregator: Aggregator,
    },
}

/// Aggregator for graph wiring
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Aggregator {
    All,
    Any,
    Majority,
    First,
    Last,
}

// =============================================================================
// Semantic Chip: The Compilable Policy Graph
// =============================================================================

/// A Semantic Chip is a complete, compilable policy unit.
///
/// It can be materialized to:
/// - Rust runtime (current LogLine)
/// - Python runtime
/// - Verilog HDL (FPGA/ASIC)
/// - SQL functions
/// - WASM modules
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticChip {
    /// Unique identifier
    pub id: String,

    /// Human-readable name
    pub name: String,

    /// Version (semver)
    pub version: String,

    /// Description
    pub description: String,

    /// The policy bits (nodes in the graph)
    pub policies: Vec<PolicyBit>,

    /// How policies are wired together
    pub wiring: Wiring,

    /// Named outputs
    pub outputs: Vec<ChipOutput>,

    /// Required effects (capabilities needed to run this chip)
    pub required_effects: Vec<Effect>,

    /// Canonical hash of the entire chip
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,

    /// TDLN translation proof (if translated from NL/DSL)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation_proof: Option<TranslationProof>,
}

/// Named output from the chip
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChipOutput {
    pub name: String,
    pub description: String,
    /// Which policy or wiring result this comes from
    pub source: String,
}

/// Effects that a chip might require
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    Read,
    Write,
    Network,
    Filesystem,
    Process,
    Wasm,
    Ledger,
    Clock,
    Random,
}

/// TDLN Translation proof
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationProof {
    pub source_text: String,
    pub source_hash: String,
    pub target_hash: String,
    pub steps: Vec<TranslationStep>,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationStep {
    pub sequence: u32,
    pub transformation: String,
    pub input_hash: String,
    pub output_hash: String,
    pub rule_applied: String,
}

// =============================================================================
// Chip Mode: Capability Configuration
// =============================================================================

/// ChipMode defines which "lines" are enabled on the chip.
/// This is the Chip as Code equivalent of Capabilities.
///
/// In hardware terms: which GPIO pins are active
/// In software terms: which effects are permitted
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChipMode {
    /// Which effects are enabled
    pub enabled_effects: HashSet<Effect>,

    /// Which policy bits are active (empty = all active)
    pub active_policies: HashSet<String>,

    /// Scoped permissions per effect
    pub scopes: HashMap<Effect, Scope>,
}

/// Scope for an effect (like address space)
/// Uses glob patterns for allow/deny matching
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scope {
    /// Allowed paths/patterns (glob syntax)
    pub allow: Vec<String>,
    /// Denied paths/patterns (glob syntax) — checked AFTER allow
    pub deny: Vec<String>,
}

impl Scope {
    /// Check if a target is permitted by this scope
    /// Order: deny wins over allow (explicit deny beats implicit allow)
    pub fn permits(&self, target: &str) -> bool {
        // If deny list matches, reject immediately
        for pattern in &self.deny {
            if Self::glob_match(pattern, target) {
                return false;
            }
        }

        // If allow list is empty, allow everything not denied
        if self.allow.is_empty() {
            return true;
        }

        // Otherwise, must match at least one allow pattern
        for pattern in &self.allow {
            if Self::glob_match(pattern, target) {
                return true;
            }
        }

        false
    }

    /// Simple glob matching (* and **)
    fn glob_match(pattern: &str, target: &str) -> bool {
        if pattern == "*" || pattern == "**" {
            return true;
        }

        // Handle ** anywhere in pattern (matches anything including /)
        if pattern.contains("**") {
            // Split on ** and check if all non-empty parts appear in order in target
            let parts: Vec<&str> = pattern.split("**").collect();

            // Special case: pattern like **/.git/** should match anything containing /.git/
            // Find the non-empty parts and check if target contains them
            let non_empty: Vec<&str> = parts.iter().filter(|p| !p.is_empty()).copied().collect();

            if non_empty.is_empty() {
                return true; // Pattern is just "**" repeated
            }

            // For patterns like **/.git/**, check if target contains the middle part
            if parts.len() >= 2 && parts[0].is_empty() && parts.last() == Some(&"") {
                // Pattern starts and ends with **, so check if middle parts exist in target
                let middle = &parts[1..parts.len() - 1];
                for part in middle {
                    if !part.is_empty() && target.contains(part) {
                        return true;
                    }
                }
                return false;
            }

            // For patterns like ./artifacts/**, check prefix
            if parts.len() == 2 {
                let prefix = parts[0];
                let suffix = parts[1];
                if prefix.is_empty() && suffix.is_empty() {
                    return true;
                }
                if prefix.is_empty() {
                    return target.ends_with(suffix);
                }
                if suffix.is_empty() {
                    return target.starts_with(prefix);
                }
                return target.starts_with(prefix) && target.ends_with(suffix);
            }
        }

        // Handle * (matches anything except /)
        if pattern.contains('*') && !pattern.contains("**") {
            let parts: Vec<&str> = pattern.split('*').collect();
            if parts.len() == 2 {
                return target.starts_with(parts[0]) && target.ends_with(parts[1]);
            }
        }

        // Exact match
        pattern == target
    }
}

/// Mode presets (official configurations)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModePreset {
    /// Read only, no external effects (DEFAULT)
    Conservative,
    /// Development: all effects, no scopes
    Dev,
    /// CI: all effects, scoped to workspace
    Ci,
    /// Ship: controlled effects for release
    Ship,
    /// DANGER: everything allowed (requires override)
    DangerAll,
}

impl ModePreset {
    /// Parse a mode preset from a string name.
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "conservative" => Some(Self::Conservative),
            "dev" => Some(Self::Dev),
            "ci" => Some(Self::Ci),
            "ship" => Some(Self::Ship),
            "danger_all" | "dangerall" => Some(Self::DangerAll),
            _ => None,
        }
    }

    /// Get the name of this preset.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Conservative => "conservative",
            Self::Dev => "dev",
            Self::Ci => "ci",
            Self::Ship => "ship",
            Self::DangerAll => "danger_all",
        }
    }
}

impl ChipMode {
    /// Conservative mode: only read, no external effects (THE DEFAULT)
    /// This is the ONLY safe default. Everything else requires explicit opt-in.
    pub fn conservative() -> Self {
        let mut enabled = HashSet::new();
        enabled.insert(Effect::Read);
        enabled.insert(Effect::Clock); // Reading time is safe
        Self {
            enabled_effects: enabled,
            active_policies: HashSet::new(), // Empty = all active
            scopes: HashMap::new(),
        }
    }

    /// Development mode: all effects, but scoped to local paths
    pub fn dev() -> Self {
        let enabled: HashSet<_> = [
            Effect::Read,
            Effect::Write,
            Effect::Filesystem,
            Effect::Ledger,
            Effect::Clock,
            Effect::Random,
        ]
        .into_iter()
        .collect();

        let mut scopes = HashMap::new();
        scopes.insert(
            Effect::Filesystem,
            Scope {
                allow: vec![
                    "./artifacts/**".to_string(),
                    "./generated/**".to_string(),
                    "/tmp/logline-*".to_string(),
                ],
                deny: vec!["/**/.git/**".to_string(), "/**/node_modules/**".to_string()],
            },
        );

        Self {
            enabled_effects: enabled,
            active_policies: HashSet::new(),
            scopes,
        }
    }

    /// CI mode: for automated pipelines
    pub fn ci() -> Self {
        let mut mode = Self::dev();
        mode.enabled_effects.insert(Effect::Network);
        mode.scopes.insert(
            Effect::Network,
            Scope {
                allow: vec![
                    "https://api.anthropic.com/**".to_string(),
                    "https://crates.io/**".to_string(),
                    "https://github.com/**".to_string(),
                ],
                deny: vec![],
            },
        );
        mode
    }

    /// Ship mode: for production releases
    pub fn ship() -> Self {
        let enabled: HashSet<_> = [
            Effect::Read,
            Effect::Write,
            Effect::Filesystem,
            Effect::Network,
            Effect::Ledger,
            Effect::Clock,
        ]
        .into_iter()
        .collect();

        let mut scopes = HashMap::new();
        scopes.insert(
            Effect::Network,
            Scope {
                allow: vec![
                    "https://crates.io/**".to_string(),
                    "https://api.github.com/**".to_string(),
                ],
                deny: vec![],
            },
        );
        scopes.insert(
            Effect::Filesystem,
            Scope {
                allow: vec!["./artifacts/**".to_string(), "./dist/**".to_string()],
                deny: vec!["**/.env*".to_string()],
            },
        );

        Self {
            enabled_effects: enabled,
            active_policies: HashSet::new(),
            scopes,
        }
    }

    /// DANGER: Allow all effects (requires override, logged as warning)
    pub fn danger_all() -> Self {
        let enabled: HashSet<_> = [
            Effect::Read,
            Effect::Write,
            Effect::Network,
            Effect::Filesystem,
            Effect::Process,
            Effect::Wasm,
            Effect::Ledger,
            Effect::Clock,
            Effect::Random,
        ]
        .into_iter()
        .collect();

        Self {
            enabled_effects: enabled,
            active_policies: HashSet::new(),
            scopes: HashMap::new(), // No restrictions
        }
    }

    /// Create from preset
    pub fn from_preset(preset: ModePreset) -> Self {
        match preset {
            ModePreset::Conservative => Self::conservative(),
            ModePreset::Dev => Self::dev(),
            ModePreset::Ci => Self::ci(),
            ModePreset::Ship => Self::ship(),
            ModePreset::DangerAll => Self::danger_all(),
        }
    }

    /// Check if an effect is allowed (basic check)
    pub fn allows(&self, effect: Effect) -> bool {
        self.enabled_effects.contains(&effect)
    }

    /// Check if all required effects are allowed (basic check)
    pub fn allows_all(&self, effects: &[Effect]) -> bool {
        effects.iter().all(|e| self.allows(*e))
    }

    /// Check if a policy bit is active
    /// Empty active_policies = ALL policies active
    pub fn is_policy_active(&self, policy_id: &str) -> bool {
        self.active_policies.is_empty() || self.active_policies.contains(policy_id)
    }

    /// Check if an effect + target is permitted (includes scope check)
    pub fn permits(&self, effect: Effect, target: Option<&str>) -> bool {
        // First: is the effect enabled at all?
        if !self.allows(effect) {
            return false;
        }

        // Second: is there a scope for this effect?
        if let Some(scope) = self.scopes.get(&effect) {
            if let Some(target) = target {
                return scope.permits(target);
            }
        }

        // No scope = allowed if effect is enabled
        true
    }

    /// Validate that mode is safe for public exposure (MCP/Cloudflare)
    pub fn is_public_safe(&self) -> bool {
        // Public-safe means no Process, no arbitrary Filesystem, no Wasm
        !self.allows(Effect::Process)
            && !self.allows(Effect::Wasm)
            && self
                .scopes
                .get(&Effect::Filesystem)
                .map(|s| !s.allow.is_empty())
                .unwrap_or(true)
    }

    /// Get the preset name for this mode (best guess based on configuration).
    pub fn preset_name(&self) -> &'static str {
        // Try to match known presets
        if self.enabled_effects.len() <= 2
            && self.enabled_effects.contains(&Effect::Read)
            && !self.enabled_effects.contains(&Effect::Network)
            && !self.enabled_effects.contains(&Effect::Process)
        {
            return "conservative";
        }
        if self.enabled_effects.contains(&Effect::Process)
            && self.enabled_effects.contains(&Effect::Wasm)
        {
            return "danger_all";
        }
        if self.enabled_effects.contains(&Effect::Network)
            && self.scopes.contains_key(&Effect::Network)
        {
            if self
                .scopes
                .get(&Effect::Network)
                .map(|s| s.allow.iter().any(|a| a.contains("crates.io")))
                .unwrap_or(false)
            {
                return "ship";
            }
            return "ci";
        }
        if self.enabled_effects.contains(&Effect::Filesystem) {
            return "dev";
        }
        "conservative"
    }
}

// =============================================================================
// Chip Telemetry: Execution Receipt
// =============================================================================

/// Telemetry from chip execution.
/// This is the "receipt" in Chip as Code terms.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChipTelemetry {
    /// Which chip was executed
    pub chip_id: String,
    pub chip_hash: String,

    /// The mode it ran in
    pub mode: ChipMode,

    /// Input (canonicalized)
    pub input: CanonSlot,

    /// Each policy bit's decision
    pub policy_decisions: Vec<PolicyDecision>,

    /// Final output
    pub output: CanonSlot,

    /// Aggregated decision from wiring
    pub decision: Decision,

    /// If Doubt, what triggered it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ghost: Option<Ghost>,

    /// Execution proof (hash chain)
    pub proof: ExecutionProof,

    /// Timestamp
    pub timestamp: String,

    /// Execution duration in nanoseconds
    pub duration_ns: u64,
}

/// Canonical slot: raw, canonical, and CID
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanonSlot {
    pub raw: serde_json::Value,
    pub canon: serde_json::Value,
    pub cid: String,
}

/// Decision from a single policy bit
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyDecision {
    pub policy_id: String,
    pub policy_hash: String,
    pub decision: Decision,
    pub evaluation_ns: u64,
    /// If the condition failed to evaluate
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// True if policy was skipped due to active_policies whitelist
    #[serde(default)]
    pub skipped: bool,
    /// Missing required fields (for Doubt decisions)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_fields: Vec<String>,
}

/// Ghost: formal uncertainty state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ghost {
    pub id: String,
    pub reason: String,
    pub missing_fields: Vec<String>,
    pub missing_evidence: Vec<String>,
    pub resolution_hint: Option<String>,
}

/// Execution proof: hash chain from input to output
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionProof {
    /// Hash chain: input → policy₁ → policy₂ → ... → output
    pub hash_chain: Vec<String>,
    /// Signature (optional)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

// =============================================================================
// ChipBundle: The canonical product artifact
// =============================================================================

/// A bundle of chips for a product (generated artifact, NOT editable)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChipBundle {
    /// Bundle version
    pub version: String,
    /// Registry version this was generated from
    pub registry_version: String,
    /// Generation timestamp
    pub generated_at: String,
    /// All chips in this bundle
    pub chips: Vec<SemanticChip>,
    /// Bundle hash (hash of all chip hashes)
    pub bundle_hash: String,
}

impl ChipBundle {
    /// Create a new bundle from chips
    pub fn new(registry_version: &str, chips: Vec<SemanticChip>) -> Self {
        use json_atomic::{canonize, cid};

        // Compute bundle hash from all chip hashes
        let chip_hashes: Vec<String> = chips
            .iter()
            .map(|c| {
                c.hash
                    .clone()
                    .unwrap_or_else(|| cid(&canonize(&serde_json::to_value(c).unwrap_or_default())))
            })
            .collect();

        let bundle_hash = cid(&canonize(&serde_json::json!({
            "chips": chip_hashes,
            "registry_version": registry_version,
        })));

        Self {
            version: "1.0.0".to_string(),
            registry_version: registry_version.to_string(),
            generated_at: chrono::Utc::now().to_rfc3339(),
            chips,
            bundle_hash,
        }
    }

    /// Get a chip by ID
    pub fn get(&self, chip_id: &str) -> Option<&SemanticChip> {
        self.chips.iter().find(|c| c.id == chip_id)
    }

    /// Verify bundle integrity
    pub fn verify(&self) -> bool {
        use json_atomic::{canonize, cid};

        let chip_hashes: Vec<String> = self
            .chips
            .iter()
            .map(|c| {
                c.hash
                    .clone()
                    .unwrap_or_else(|| cid(&canonize(&serde_json::to_value(c).unwrap_or_default())))
            })
            .collect();

        let expected_hash = cid(&canonize(&serde_json::json!({
            "chips": chip_hashes,
            "registry_version": self.registry_version,
        })));

        expected_hash == self.bundle_hash
    }
}

/// ChipBinder: Maps command_id → chip_id → handler
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChipBinder {
    /// command_id → chip_id
    pub command_to_chip: std::collections::HashMap<String, String>,
    /// chip_id → handler_name (if handler exists)
    pub chip_to_handler: std::collections::HashMap<String, String>,
}

impl ChipBinder {
    pub fn new() -> Self {
        Self {
            command_to_chip: std::collections::HashMap::new(),
            chip_to_handler: std::collections::HashMap::new(),
        }
    }

    /// Bind a command to a chip
    pub fn bind_command(&mut self, command_id: &str, chip_id: &str) {
        self.command_to_chip
            .insert(command_id.to_string(), chip_id.to_string());
    }

    /// Bind a chip to a handler
    pub fn bind_handler(&mut self, chip_id: &str, handler_name: &str) {
        self.chip_to_handler
            .insert(chip_id.to_string(), handler_name.to_string());
    }

    /// Get chip_id for a command
    pub fn get_chip(&self, command_id: &str) -> Option<&str> {
        self.command_to_chip.get(command_id).map(|s| s.as_str())
    }

    /// Get handler for a chip
    pub fn get_handler(&self, chip_id: &str) -> Option<&str> {
        self.chip_to_handler.get(chip_id).map(|s| s.as_str())
    }
}

impl Default for ChipBinder {
    fn default() -> Self {
        Self::new()
    }
}

// =============================================================================
// Chip Builder (Fluent API)
// =============================================================================

impl SemanticChip {
    pub fn builder(id: impl Into<String>) -> SemanticChipBuilder {
        SemanticChipBuilder {
            id: id.into(),
            name: String::new(),
            version: "1.0.0".to_string(),
            description: String::new(),
            policies: Vec::new(),
            wiring: None,
            outputs: Vec::new(),
            required_effects: Vec::new(),
        }
    }
}

pub struct SemanticChipBuilder {
    id: String,
    name: String,
    version: String,
    description: String,
    policies: Vec<PolicyBit>,
    wiring: Option<Wiring>,
    outputs: Vec<ChipOutput>,
    required_effects: Vec<Effect>,
}

impl SemanticChipBuilder {
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = version.into();
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    pub fn policy(mut self, policy: PolicyBit) -> Self {
        self.policies.push(policy);
        self
    }

    pub fn wiring(mut self, wiring: Wiring) -> Self {
        self.wiring = Some(wiring);
        self
    }

    pub fn output(mut self, name: impl Into<String>, source: impl Into<String>) -> Self {
        self.outputs.push(ChipOutput {
            name: name.into(),
            description: String::new(),
            source: source.into(),
        });
        self
    }

    pub fn requires(mut self, effect: Effect) -> Self {
        self.required_effects.push(effect);
        self
    }

    /// Set all required effects at once
    pub fn effects(mut self, effects: Vec<Effect>) -> Self {
        self.required_effects = effects;
        self
    }

    pub fn build(self) -> SemanticChip {
        let policy_ids: Vec<_> = self.policies.iter().map(|p| p.id.clone()).collect();

        let mut chip = SemanticChip {
            id: self.id,
            name: self.name,
            version: self.version,
            description: self.description,
            policies: self.policies,
            wiring: self.wiring.unwrap_or(Wiring::All {
                policies: policy_ids,
            }),
            outputs: self.outputs,
            required_effects: self.required_effects,
            hash: None,
            translation_proof: None,
        };

        // Compute hash for the chip
        chip.compute_hash();
        chip
    }
}

impl SemanticChip {
    /// Compute and set the canonical hash for this chip
    pub fn compute_hash(&mut self) {
        use json_atomic::{canonize, cid};

        // First, compute hashes for all policy bits
        for policy in &mut self.policies {
            policy.compute_hash();
        }

        // Then compute chip hash (excluding the hash field itself)
        let hashable = serde_json::json!({
            "id": self.id,
            "name": self.name,
            "version": self.version,
            "description": self.description,
            "policies": self.policies.iter().map(|p| p.hash.clone()).collect::<Vec<_>>(),
            "wiring": serde_json::to_value(&self.wiring).unwrap_or_default(),
            "outputs": serde_json::to_value(&self.outputs).unwrap_or_default(),
            "required_effects": serde_json::to_value(&self.required_effects).unwrap_or_default(),
        });

        self.hash = Some(cid(&canonize(&hashable)));
    }

    /// Verify this chip's hash matches its content
    pub fn verify_hash(&self) -> bool {
        use json_atomic::{canonize, cid};

        let Some(stored_hash) = &self.hash else {
            return false;
        };

        let hashable = serde_json::json!({
            "id": self.id,
            "name": self.name,
            "version": self.version,
            "description": self.description,
            "policies": self.policies.iter().map(|p| p.hash.clone()).collect::<Vec<_>>(),
            "wiring": serde_json::to_value(&self.wiring).unwrap_or_default(),
            "outputs": serde_json::to_value(&self.outputs).unwrap_or_default(),
            "required_effects": serde_json::to_value(&self.required_effects).unwrap_or_default(),
        });

        let computed = cid(&canonize(&hashable));
        &computed == stored_hash
    }
}

impl PolicyBit {
    /// Compute and set the canonical hash for this policy bit
    pub fn compute_hash(&mut self) {
        use json_atomic::{canonize, cid};

        let hashable = serde_json::json!({
            "id": self.id,
            "name": self.name,
            "description": self.description,
            "condition": serde_json::to_value(&self.condition).unwrap_or_default(),
            "fallback": serde_json::to_value(self.fallback).unwrap_or_default(),
            "required_fields": self.required_fields,
        });

        self.hash = Some(cid(&canonize(&hashable)));
    }

    /// Verify this policy bit's hash matches its content
    pub fn verify_hash(&self) -> bool {
        use json_atomic::{canonize, cid};

        let Some(stored_hash) = &self.hash else {
            return false;
        };

        let hashable = serde_json::json!({
            "id": self.id,
            "name": self.name,
            "description": self.description,
            "condition": serde_json::to_value(&self.condition).unwrap_or_default(),
            "fallback": serde_json::to_value(self.fallback).unwrap_or_default(),
            "required_fields": self.required_fields,
        });

        let computed = cid(&canonize(&hashable));
        &computed == stored_hash
    }
}

// =============================================================================
// Policy Bit Builder
// =============================================================================

impl PolicyBit {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> PolicyBitBuilder {
        PolicyBitBuilder {
            id: id.into(),
            name: name.into(),
            description: String::new(),
            condition: None,
            fallback: Decision::Deny,
            required_fields: Vec::new(),
        }
    }
}

pub struct PolicyBitBuilder {
    id: String,
    name: String,
    description: String,
    condition: Option<Expression>,
    fallback: Decision,
    required_fields: Vec<Vec<String>>,
}

impl PolicyBitBuilder {
    pub fn description(mut self, desc: impl Into<String>) -> Self {
        self.description = desc.into();
        self
    }

    pub fn condition(mut self, expr: Expression) -> Self {
        self.condition = Some(expr);
        self
    }

    pub fn fallback(mut self, decision: Decision) -> Self {
        self.fallback = decision;
        self
    }

    /// Add a required field path (e.g., ["user", "account_type"])
    pub fn requires(mut self, path: &[&str]) -> Self {
        self.required_fields
            .push(path.iter().map(|s| s.to_string()).collect());
        self
    }

    pub fn build(self) -> PolicyBit {
        PolicyBit {
            id: self.id,
            name: self.name,
            description: self.description,
            condition: self.condition.unwrap_or(Expression::Literal {
                value: serde_json::Value::Bool(true),
            }),
            fallback: self.fallback,
            required_fields: self.required_fields,
            hash: None,
        }
    }
}

// =============================================================================
// Expression Helpers
// =============================================================================

impl Expression {
    /// Create a context reference
    pub fn context(path: &[&str]) -> Self {
        Expression::ContextRef {
            path: path.iter().map(|s| s.to_string()).collect(),
            fallback: None,
        }
    }

    /// Create a literal
    pub fn literal(value: impl Into<serde_json::Value>) -> Self {
        Expression::Literal {
            value: value.into(),
        }
    }

    /// Create an equality check
    pub fn eq(left: Expression, right: Expression) -> Self {
        Expression::Binary {
            operator: Operator::Eq,
            left: Box::new(left),
            right: Box::new(right),
        }
    }

    /// Create a greater-than check
    pub fn gt(left: Expression, right: Expression) -> Self {
        Expression::Binary {
            operator: Operator::Gt,
            left: Box::new(left),
            right: Box::new(right),
        }
    }

    /// Create a NOT expression
    #[allow(clippy::should_implement_trait)]
    pub fn not(expr: Expression) -> Self {
        Expression::Unary {
            operator: Operator::Not,
            argument: Box::new(expr),
        }
    }

    /// Create an AND expression
    pub fn and(left: Expression, right: Expression) -> Self {
        Expression::Binary {
            operator: Operator::And,
            left: Box::new(left),
            right: Box::new(right),
        }
    }

    /// Create an OR expression
    pub fn or(left: Expression, right: Expression) -> Self {
        Expression::Binary {
            operator: Operator::Or,
            left: Box::new(left),
            right: Box::new(right),
        }
    }
}

// =============================================================================
// Example: Building the Premium Download Chip
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_premium_download_chip() {
        // "Premium users can download if they have quota and file is not restricted"

        let is_premium = PolicyBit::new("is_premium", "User is premium")
            .description("Check if user has premium account type")
            .condition(Expression::eq(
                Expression::context(&["user", "account_type"]),
                Expression::literal("premium"),
            ))
            .fallback(Decision::Deny)
            .build();

        let has_quota = PolicyBit::new("has_quota", "Has download quota")
            .description("Check if user has available download quota")
            .condition(Expression::gt(
                Expression::context(&["user", "download_quota"]),
                Expression::literal(0),
            ))
            .fallback(Decision::Deny)
            .build();

        let file_allowed = PolicyBit::new("file_allowed", "File not restricted")
            .description("Check if file is not marked as restricted")
            .condition(Expression::not(Expression::context(&[
                "file",
                "is_restricted",
            ])))
            .fallback(Decision::Deny)
            .build();

        let chip = SemanticChip::builder("premium_download")
            .name("Premium Download Policy")
            .version("1.0.0")
            .description(
                "Premium users can download files if they have quota and file is not restricted",
            )
            .policy(is_premium)
            .policy(has_quota)
            .policy(file_allowed)
            .wiring(Wiring::All {
                policies: vec![
                    "is_premium".to_string(),
                    "has_quota".to_string(),
                    "file_allowed".to_string(),
                ],
            })
            .output("allow_download", "wiring")
            .build();

        assert_eq!(chip.id, "premium_download");
        assert_eq!(chip.policies.len(), 3);

        // Serialize to JSON to verify structure
        let json = serde_json::to_string_pretty(&chip).unwrap();
        println!("{}", json);

        // The chip is now a ~50-100 line JSON file that can be:
        // - Executed by LogLine runtime
        // - Compiled to Python
        // - Synthesized to Verilog
        // - Converted to SQL
    }
}
