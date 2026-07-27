//! # LogLine Engine
//!
//! The Engine is the single execution boundary for all LogLine commands.
//! Every command, regardless of surface (CLI, API, MCP), flows through here.
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────┐
//! │                         ENGINE                               │
//! │                                                              │
//! │  ┌──────────┐    ┌──────────┐    ┌──────────┐              │
//! │  │ Registry │───▶│  Policy  │───▶│ Handler  │              │
//! │  │  Lookup  │    │   Gate   │    │ Dispatch │              │
//! │  └──────────┘    └──────────┘    └──────────┘              │
//! │       │               │               │                     │
//! │       ▼               ▼               ▼                     │
//! │  ┌─────────────────────────────────────────────────────┐   │
//! │  │                 Receipt Builder                      │   │
//! │  │  (canonical hashes, telemetry, proof chain)         │   │
//! │  └─────────────────────────────────────────────────────┘   │
//! └─────────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Invariants
//!
//! 1. Every execution returns a `ReceiptBundle` - no silent returns
//! 2. All hashes derive from `json_atomic::canonize` output
//! 3. Schema validation failures result in `Deny`, not `Doubt`
//! 4. Policy evaluation happens before handler execution
//! 5. Handlers never bypass the policy gate

use anyhow::{anyhow, Context, Result};
use chrono::Utc;
use json_atomic::{canonize, cid};
use jsonschema::JSONSchema;
use logline_core::{
    CanonSlot, ChipTelemetryRecord, CommandContract, CommandIndex, ContextFrame,
    Effect as CoreEffect, Invocation, PlanSlot, PolicyDecisionRecord, PolicyVerdict, ReceiptBundle,
    ReceiptProof, Status, VerifyReport,
};
use serde_json::Value as Json;
use std::path::PathBuf;
use uuid::Uuid;

use crate::chip::{
    ChipMode, ChipTelemetry, Decision, Effect, Expression, ModePreset, PolicyBit, SemanticChip,
    Wiring,
};
use crate::chip_runtime::ChipRuntime;
use crate::handlers::{handler_by_name, Handler};
use crate::policy::Capabilities;

// =============================================================================
// PUBLIC API
// =============================================================================

/// The LogLine execution engine.
///
/// Loads command contracts from the registry and executes them through
/// a policy-gated pipeline that produces auditable receipts.
#[derive(Debug, Clone)]
pub struct Engine {
    /// Repository root path.
    pub root: PathBuf,
    /// Command registry loaded from `generated/command_index.json`.
    pub index: CommandIndex,
}

impl Engine {
    /// Load the engine from a repository root.
    ///
    /// Reads `generated/command_index.json` and initializes the registry.
    pub fn load_from_root(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        let index_path = root.join("generated/command_index.json");
        let content = std::fs::read_to_string(&index_path)
            .with_context(|| format!("failed to read registry at {:?}", index_path))?;
        let index: CommandIndex =
            serde_json::from_str(&content).context("failed to parse command_index.json")?;
        Ok(Self { root, index })
    }

    /// Find a command contract by ID.
    pub fn contract(&self, command_id: &str) -> Option<CommandContract> {
        self.index
            .commands
            .iter()
            .find(|c| c.id == command_id)
            .cloned()
    }

    /// Execute a command with the default mode.
    pub fn execute(&self, invocation: Invocation) -> Result<ExecutionResult> {
        let mode = self.resolve_mode(&invocation);
        self.execute_with_mode(invocation, mode)
    }

    /// Execute a command with an explicit mode.
    pub fn execute_with_mode(
        &self,
        invocation: Invocation,
        mode: ChipMode,
    ) -> Result<ExecutionResult> {
        let pipeline = ExecutionPipeline::new(self, invocation, mode);
        pipeline.run()
    }

    /// Resolve the execution mode from invocation metadata.
    fn resolve_mode(&self, invocation: &Invocation) -> ChipMode {
        invocation
            .meta
            .mode
            .as_ref()
            .and_then(|m| ModePreset::parse(m))
            .map(ChipMode::from_preset)
            .unwrap_or_else(ChipMode::conservative)
    }
}

/// Result of command execution.
#[derive(Debug, Clone)]
pub struct ExecutionResult {
    /// The command output.
    pub output: Json,
    /// The auditable receipt with hashes and telemetry.
    pub receipt: ReceiptBundle,
    /// Execution context for continuity.
    pub context_frame: ContextFrame,
    /// Human-readable narrative of execution.
    pub narrative_context_md: String,
    /// Handoff document for session continuity.
    pub handoff_md: String,
    /// Chip evaluation telemetry.
    pub chip_telemetry: Option<ChipTelemetry>,
}

/// Context passed to command handlers.
///
/// Contains everything a handler needs to execute, including
/// policy verdicts and capability constraints.
#[derive(Debug, Clone)]
pub struct EngineCtx {
    /// Repository root path.
    pub root: PathBuf,
    /// Path to the ledger file.
    pub ledger_file: PathBuf,
    /// Capability constraints.
    pub caps: Capabilities,
    /// The original invocation.
    pub invocation: Invocation,
    /// The command contract.
    pub contract: CommandContract,
    /// Policy evaluation result.
    pub policy: PolicyVerdict,
    /// Unique invocation identifier.
    pub invocation_id: String,
    /// Trace identifier for distributed tracing.
    pub trace_id: String,
    /// Chip telemetry from policy evaluation.
    pub chip_telemetry: Option<ChipTelemetry>,
}

// =============================================================================
// EXECUTION PIPELINE
// =============================================================================

/// The execution pipeline orchestrates command execution.
///
/// Follows the Lei Fractal: Identidade → Política → Registro → Execução → Prova → Memória
struct ExecutionPipeline<'a> {
    engine: &'a Engine,
    invocation: Invocation,
    mode: ChipMode,
    invocation_id: String,
    trace_id: String,
}

impl<'a> ExecutionPipeline<'a> {
    fn new(engine: &'a Engine, invocation: Invocation, mode: ChipMode) -> Self {
        let invocation_id = Uuid::new_v4().to_string();
        let trace_id = invocation
            .meta
            .trace_id
            .clone()
            .unwrap_or_else(|| invocation_id.clone());

        Self {
            engine,
            invocation,
            mode,
            invocation_id,
            trace_id,
        }
    }

    fn run(self) -> Result<ExecutionResult> {
        // 1. IDENTIDADE: Resolve contract from registry
        let contract = self.resolve_contract()?;

        // 2. Canonize input at boundary
        let (input_raw, input_canon, input_cid) = self.canonize_input();

        // 3. POLÍTICA: Validate schema and evaluate policy
        let mut verify = VerifyReport::new();
        let schema_valid = self.validate_input_schema(&contract, &input_canon, &mut verify);
        let chip_telemetry = self.evaluate_policy(&contract)?;
        let policy = self.build_policy_verdict(&chip_telemetry);

        // 4. Determine execution status
        let should_execute = schema_valid && policy.status != Status::Deny;

        // 5. EXECUÇÃO: Run handler if allowed
        let (output_raw, plan_slot) = if should_execute {
            let ctx = self.build_context(&contract, &policy, &chip_telemetry);
            self.execute_handler(&ctx, &input_canon, &mut verify)?
        } else {
            self.skip_execution(&mut verify, schema_valid, &policy);
            (serde_json::json!({}), None)
        };

        // 6. Canonize output at boundary
        let (output_canon, output_cid) = self.canonize_output(&output_raw);
        self.verify_output_schema(&contract, &output_canon, &policy, &mut verify);

        // 7. PROVA: Build receipt
        let status = self.compute_status(schema_valid, &policy, &verify);
        let badge = self.compute_badge(&status);
        let receipt = self.build_receipt(
            &contract,
            &status,
            &badge,
            &policy,
            input_raw,
            input_canon,
            input_cid.clone(),
            output_raw.clone(),
            output_canon,
            output_cid.clone(),
            plan_slot,
            &chip_telemetry,
            verify,
        );

        // 8. MEMÓRIA: Build continuity artifacts
        let context_frame = self.build_context_frame();
        let narrative_context_md = self.render_narrative(&receipt);
        let handoff_md = self.render_handoff(&receipt, &context_frame);

        Ok(ExecutionResult {
            output: output_raw,
            receipt,
            context_frame,
            narrative_context_md,
            handoff_md,
            chip_telemetry: Some(chip_telemetry),
        })
    }

    // -------------------------------------------------------------------------
    // Pipeline Steps
    // -------------------------------------------------------------------------

    fn resolve_contract(&self) -> Result<CommandContract> {
        self.engine
            .contract(&self.invocation.command_id)
            .ok_or_else(|| anyhow!("unknown command: {}", self.invocation.command_id))
    }

    fn canonize_input(&self) -> (Json, Json, String) {
        let raw = self.invocation.input.clone();
        let canon = canonize(&raw);
        let hash = cid(&canon);
        (raw, canon, hash)
    }

    fn canonize_output(&self, raw: &Json) -> (Json, String) {
        let canon = canonize(raw);
        let hash = cid(&canon);
        (canon, hash)
    }

    fn validate_input_schema(
        &self,
        contract: &CommandContract,
        input: &Json,
        verify: &mut VerifyReport,
    ) -> bool {
        let result = validate_schema(&contract.input_schema, input);
        let valid = result.is_ok();
        verify.add("schema.input", valid, result.err().map(|e| e.to_string()));
        valid
    }

    fn verify_output_schema(
        &self,
        contract: &CommandContract,
        output: &Json,
        policy: &PolicyVerdict,
        verify: &mut VerifyReport,
    ) {
        if policy.status == Status::Deny {
            verify.add("schema.output", true, Some("skipped: policy deny".into()));
        } else {
            let valid = validate_schema(&contract.output_schema, output).is_ok();
            verify.add("schema.output", valid, None);
        }
    }

    fn evaluate_policy(&self, contract: &CommandContract) -> Result<ChipTelemetry> {
        let chip = build_semantic_chip(contract);
        let mut runtime = ChipRuntime::new();
        runtime.load_chip(chip);
        runtime.execute(
            &contract.id,
            self.invocation.input.clone(),
            Some(self.mode.clone()),
        )
    }

    fn build_policy_verdict(&self, telemetry: &ChipTelemetry) -> PolicyVerdict {
        let reasons: Vec<String> = telemetry
            .policy_decisions
            .iter()
            .filter(|d| d.decision != Decision::Allow)
            .map(|d| format!("{}: {:?}", d.policy_id, d.decision))
            .collect();

        let ghost = if telemetry.decision == Decision::Doubt {
            telemetry.ghost.as_ref().map(|g| logline_core::Ghost {
                missing_fields: g.missing_fields.clone(),
                missing_evidence: g.missing_evidence.clone(),
            })
        } else {
            None
        };

        PolicyVerdict {
            status: decision_to_status(telemetry.decision),
            reasons,
            ghost,
            override_reason: self
                .invocation
                .meta
                .override_info
                .as_ref()
                .map(|o| o.reason.clone()),
        }
    }

    fn build_context(
        &self,
        contract: &CommandContract,
        policy: &PolicyVerdict,
        chip_telemetry: &ChipTelemetry,
    ) -> EngineCtx {
        EngineCtx {
            root: self.engine.root.clone(),
            ledger_file: self.engine.root.join("artifacts/ledger.jsonl"),
            caps: Capabilities::from_mode(&self.mode),
            invocation: self.invocation.clone(),
            contract: contract.clone(),
            policy: policy.clone(),
            invocation_id: self.invocation_id.clone(),
            trace_id: self.trace_id.clone(),
            chip_telemetry: Some(chip_telemetry.clone()),
        }
    }

    fn execute_handler(
        &self,
        ctx: &EngineCtx,
        input: &Json,
        verify: &mut VerifyReport,
    ) -> Result<(Json, Option<PlanSlot>)> {
        let handler = handler_by_name(&ctx.contract.handler)?;

        match handler {
            Handler::Direct(f) => {
                verify.add("exec.mode", true, Some("direct".into()));
                let output = f(ctx, input)?;
                Ok((output, None))
            }
            Handler::PlanApply { plan, apply } => {
                verify.add("exec.mode", true, Some("plan_apply".into()));
                let plan_json = plan(ctx, input)?;

                let plan_slot = PlanSlot {
                    plan: canonize(&plan_json),
                    plan_cid: cid(&canonize(&plan_json)),
                };

                if ctx.invocation.meta.dry_run || ctx.invocation.meta.plan_only {
                    verify.add(
                        "exec.apply_skipped",
                        true,
                        Some("dry_run or plan_only".into()),
                    );
                    Ok((plan_json, Some(plan_slot)))
                } else {
                    let output = apply(ctx, input, &plan_json)?;
                    Ok((output, Some(plan_slot)))
                }
            }
        }
    }

    fn skip_execution(
        &self,
        verify: &mut VerifyReport,
        schema_valid: bool,
        policy: &PolicyVerdict,
    ) {
        let reason = if !schema_valid {
            "schema validation failed"
        } else if policy.status == Status::Deny {
            "policy deny"
        } else {
            "unknown"
        };
        verify.add("exec.skipped", true, Some(reason.into()));
    }

    fn compute_status(
        &self,
        schema_valid: bool,
        policy: &PolicyVerdict,
        verify: &VerifyReport,
    ) -> Status {
        if !schema_valid {
            return Status::Deny;
        }
        if policy.status == Status::Deny {
            return Status::Deny;
        }
        if policy.status == Status::Doubt {
            return Status::Doubt;
        }

        // Check output schema
        let output_valid = verify
            .checks
            .iter()
            .find(|c| c.name == "schema.output")
            .map(|c| c.ok)
            .unwrap_or(true);

        if !output_valid {
            return Status::Doubt;
        }

        Status::Allow
    }

    fn compute_badge(&self, status: &Status) -> String {
        match status {
            Status::Allow => {
                if self.invocation.meta.override_info.is_some() {
                    "ALLOW_OVERRIDE".to_string()
                } else {
                    "ALLOW".to_string()
                }
            }
            Status::Deny => "DENY".to_string(),
            Status::Doubt => "DOUBT".to_string(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_receipt(
        &self,
        contract: &CommandContract,
        status: &Status,
        badge: &str,
        policy: &PolicyVerdict,
        input_raw: Json,
        input_canon: Json,
        input_cid: String,
        output_raw: Json,
        output_canon: Json,
        output_cid: String,
        plan: Option<PlanSlot>,
        telemetry: &ChipTelemetry,
        verify: VerifyReport,
    ) -> ReceiptBundle {
        let chip_telemetry_record = ChipTelemetryRecord {
            chip_id: telemetry.chip_id.clone(),
            chip_hash: telemetry.chip_hash.clone(),
            mode_preset: None,
            policy_decisions: telemetry
                .policy_decisions
                .iter()
                .map(|d| PolicyDecisionRecord {
                    policy_id: d.policy_id.clone(),
                    policy_hash: d.policy_hash.clone(),
                    decision: decision_to_status(d.decision),
                    evaluation_ns: d.evaluation_ns,
                    skipped: d.skipped,
                    missing_fields: d.missing_fields.clone(),
                })
                .collect(),
            duration_ns: telemetry.duration_ns,
        };

        let proof = ReceiptProof {
            hash_chain: telemetry.proof.hash_chain.clone(),
            chip_hash: Some(telemetry.chip_hash.clone()),
            policy_hashes: telemetry
                .policy_decisions
                .iter()
                .filter(|d| !d.skipped)
                .map(|d| d.policy_hash.clone())
                .collect(),
            signature: telemetry.proof.signature.clone(),
        };

        ReceiptBundle {
            command_id: contract.id.clone(),
            invocation_id: self.invocation_id.clone(),
            created_at: Utc::now(),
            status: status.clone(),
            badge: badge.to_string(),
            policy: Some(policy.clone()),
            input: CanonSlot {
                raw: input_raw,
                canon: input_canon,
                cid: input_cid,
            },
            output: CanonSlot {
                raw: output_raw,
                canon: output_canon,
                cid: output_cid,
            },
            plan,
            chip_telemetry: Some(chip_telemetry_record),
            proof: Some(proof),
            verify,
        }
    }

    fn build_context_frame(&self) -> ContextFrame {
        ContextFrame {
            trace_id: self.trace_id.clone(),
            invocation_id: self.invocation_id.clone(),
            law_version: "law:v1".to_string(),
            registry_version: self.engine.index.registry_version.clone(),
            current_lens: self.invocation.meta.lens.clone(),
            caps_summary: serde_json::json!({
                "mode": self.mode.preset_name(),
            }),
        }
    }

    fn render_narrative(&self, receipt: &ReceiptBundle) -> String {
        format!(
            r#"# Narrative Context

## Execution Summary

- **Command**: `{}`
- **Invocation ID**: `{}`
- **Status**: `{}`
- **Badge**: `{}`

## Canonical Hashes

- **Input CID**: `{}`
- **Output CID**: `{}`

## Next Steps

This receipt is safe to hand to another agent or to re-run deterministically.
Use the same `command_id` and `input.canon` for exact replay.
"#,
            receipt.command_id,
            receipt.invocation_id,
            format!("{:?}", receipt.status).to_lowercase(),
            receipt.badge,
            receipt.input.cid,
            receipt.output.cid
        )
    }

    fn render_handoff(&self, receipt: &ReceiptBundle, ctx: &ContextFrame) -> String {
        format!(
            r#"# Handoff

## Session State

- **Trace ID**: `{}`
- **Invocation ID**: `{}`
- **Registry Version**: `{}`

## Continuation

1. Inspect `artifacts/receipt.json` for the canonical record
2. To re-run: use command `{}` with the same canonical input
3. Status: `{}`

## Proof of Execution

This handoff is anchored to the ledger and can be verified.
"#,
            ctx.trace_id,
            receipt.invocation_id,
            ctx.registry_version,
            receipt.command_id,
            receipt.badge
        )
    }
}

// =============================================================================
// INTERNAL FUNCTIONS
// =============================================================================

/// Build a semantic chip from a command contract.
fn build_semantic_chip(contract: &CommandContract) -> SemanticChip {
    let policy = PolicyBit::new("input_schema_valid", "Input passes JSON schema")
        .description("Validates input against contract schema")
        .condition(Expression::Literal {
            value: serde_json::json!(true),
        })
        .build();

    let effects: Vec<Effect> = contract
        .effects
        .iter()
        .map(|e| match e {
            CoreEffect::Read => Effect::Read,
            CoreEffect::Write => Effect::Write,
            CoreEffect::Network => Effect::Network,
            CoreEffect::Filesystem => Effect::Filesystem,
            CoreEffect::Process => Effect::Process,
            CoreEffect::Wasm => Effect::Wasm,
        })
        .collect();

    SemanticChip::builder(&contract.id)
        .name(&contract.summary)
        .description(&contract.summary)
        .policy(policy)
        .wiring(Wiring::All {
            policies: vec!["input_schema_valid".to_string()],
        })
        .effects(effects)
        .build()
}

/// Convert chip decision to status.
fn decision_to_status(decision: Decision) -> Status {
    match decision {
        Decision::Allow => Status::Allow,
        Decision::Deny => Status::Deny,
        Decision::Doubt => Status::Doubt,
    }
}

/// Validate JSON against a JSON Schema.
fn validate_schema(schema: &Json, instance: &Json) -> Result<()> {
    let schema_str = serde_json::to_string(schema).context("serialize schema")?;
    let schema_value: serde_json::Value =
        serde_json::from_str(&schema_str).context("parse schema")?;

    // Leak to get 'static lifetime required by JSONSchema
    let leaked: &'static serde_json::Value = Box::leak(Box::new(schema_value));

    let compiled = JSONSchema::compile(leaked).context("compile schema")?;
    if let Err(errors) = compiled.validate(instance) {
        let msgs: Vec<String> = errors.map(|e| e.to_string()).collect();
        return Err(anyhow!(msgs.join("; ")));
    }
    Ok(())
}
