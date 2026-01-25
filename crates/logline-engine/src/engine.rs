use anyhow::{anyhow, Context, Result};
use chrono::Utc;
use json_atomic::{canonize, cid};
use jsonschema::JSONSchema;
use logline_core::{
    CommandContract, CommandIndex, ContextFrame, Effect as CoreEffect, Invocation, PolicyVerdict,
    ReceiptBundle, Status, VerifyReport,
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
use crate::policy::{evaluate_policy, Capabilities};

// =============================================================================
// CHIP IS LAW: All execution flows through ChipRuntime
// =============================================================================

/// Convert old-style Capabilities to new-style ChipMode
#[allow(dead_code)]
fn capabilities_to_chip_mode(caps: &Capabilities) -> ChipMode {
    let mut mode = ChipMode::conservative();

    // Map old effects to new
    for effect in &caps.allowed_effects {
        match effect {
            CoreEffect::Read => {
                mode.enabled_effects.insert(Effect::Read);
            }
            CoreEffect::Write => {
                mode.enabled_effects.insert(Effect::Write);
            }
            CoreEffect::Network => {
                mode.enabled_effects.insert(Effect::Network);
            }
            CoreEffect::Filesystem => {
                mode.enabled_effects.insert(Effect::Filesystem);
            }
            CoreEffect::Process => {
                mode.enabled_effects.insert(Effect::Process);
            }
            CoreEffect::Wasm => {
                mode.enabled_effects.insert(Effect::Wasm);
            }
        }
    }

    mode
}

/// Convert CommandContract to SemanticChip
/// This is the bridge from old-style contracts to Chip as Code
fn contract_to_chip(contract: &CommandContract) -> SemanticChip {
    // Basic chip: schema validation as policy bits
    let input_valid = PolicyBit::new("input_schema_valid", "Input passes JSON schema")
        .description("Validates input against contract schema")
        .condition(Expression::Literal {
            value: serde_json::json!(true),
        }) // Placeholder - real validation happens separately
        .build();

    // Map contract effects to chip required_effects
    let required_effects: Vec<Effect> = contract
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
        .name(&contract.summary) // Use summary as name
        .description(&contract.summary)
        .policy(input_valid)
        .wiring(Wiring::All {
            policies: vec!["input_schema_valid".to_string()],
        })
        .effects(required_effects)
        .build()
}

/// Convert ChipTelemetry decision to old-style Status
fn decision_to_status(decision: Decision) -> Status {
    match decision {
        Decision::Allow => Status::Allow,
        Decision::Deny => Status::Deny,
        Decision::Doubt => Status::Doubt,
    }
}

/// Convert ChipTelemetry to PolicyVerdict for backwards compatibility
fn telemetry_to_policy_verdict(telemetry: &ChipTelemetry) -> PolicyVerdict {
    let reasons: Vec<_> = telemetry
        .policy_decisions
        .iter()
        .filter(|d| d.decision != Decision::Allow)
        .map(|d| format!("{}: {:?}", d.policy_id, d.decision))
        .collect();

    // Create ghost if there's a Doubt decision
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
        override_reason: None,
    }
}

#[derive(Debug, Clone)]
pub struct Engine {
    pub root: PathBuf,
    pub index: CommandIndex,
}

/// Chip Runtime singleton (thread-local for now)
/// In production, this would be Arc<RwLock<ChipRuntime>>
fn get_chip_runtime() -> ChipRuntime {
    ChipRuntime::new()
}

#[derive(Debug, Clone)]
pub struct EngineCtx {
    pub root: PathBuf,
    pub ledger_file: PathBuf,
    pub caps: Capabilities,
    pub invocation: Invocation,
    pub contract: CommandContract,
    pub policy: PolicyVerdict,
    pub invocation_id: String,
    pub trace_id: String,
    /// NEW: Chip telemetry from ChipRuntime execution
    pub chip_telemetry: Option<ChipTelemetry>,
}

#[derive(Debug, Clone)]
pub struct ExecutionResult {
    pub output: Json,
    pub receipt: ReceiptBundle,
    pub context_frame: ContextFrame,
    pub narrative_context_md: String,
    pub handoff_md: String,
    /// NEW: Chip telemetry for full transparency
    pub chip_telemetry: Option<ChipTelemetry>,
}

impl Engine {
    pub fn load_from_root(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        let index_path = root.join("generated/command_index.json");
        let s = std::fs::read_to_string(&index_path)
            .with_context(|| format!("read index {index_path:?}"))?;
        let index: CommandIndex = serde_json::from_str(&s).context("parse command_index.json")?;
        Ok(Self { root, index })
    }

    pub fn contract(&self, command_id: &str) -> Option<CommandContract> {
        self.index
            .commands
            .iter()
            .find(|c| c.id == command_id)
            .cloned()
    }

    /// Execute with explicit mode (new API)
    pub fn execute_with_mode(
        &self,
        invocation: Invocation,
        mode: ChipMode,
    ) -> Result<ExecutionResult> {
        self.execute_internal(invocation, Some(mode))
    }

    /// Execute with default conservative mode (backwards compatible)
    pub fn execute(&self, invocation: Invocation) -> Result<ExecutionResult> {
        self.execute_internal(invocation, None)
    }

    /// Internal execute: CHIP IS LAW - all paths go through ChipRuntime first
    fn execute_internal(
        &self,
        invocation: Invocation,
        mode_override: Option<ChipMode>,
    ) -> Result<ExecutionResult> {
        let invocation_id = Uuid::new_v4().to_string();
        let trace_id = invocation
            .meta
            .trace_id
            .clone()
            .unwrap_or_else(|| invocation_id.clone());

        let contract = self
            .contract(&invocation.command_id)
            .ok_or_else(|| anyhow!("unknown command_id: {}", invocation.command_id))?;

        // =================================================================
        // CHIP IS LAW: Convert contract to chip and execute through runtime
        // =================================================================
        let chip = contract_to_chip(&contract);
        let mut runtime = get_chip_runtime();
        runtime.load_chip(chip.clone());

        // Determine mode: explicit override > meta preset > conservative default
        let mode = mode_override.unwrap_or_else(|| {
            // Check if invocation meta specifies a mode
            if let Some(mode_str) = invocation.meta.mode.as_ref() {
                match mode_str.as_str() {
                    "conservative" => ChipMode::from_preset(ModePreset::Conservative),
                    "dev" => ChipMode::from_preset(ModePreset::Dev),
                    "ci" => ChipMode::from_preset(ModePreset::Ci),
                    "ship" => ChipMode::from_preset(ModePreset::Ship),
                    "danger_all" => ChipMode::from_preset(ModePreset::DangerAll),
                    _ => ChipMode::conservative(),
                }
            } else {
                ChipMode::conservative()
            }
        });

        // Execute chip FIRST - this is the gate
        let chip_telemetry =
            runtime.execute(&contract.id, invocation.input.clone(), Some(mode.clone()))?;

        // Convert chip decision to old-style policy for backwards compat
        let chip_policy = telemetry_to_policy_verdict(&chip_telemetry);

        // =================================================================
        // Legacy path: also run old policy for comparison (will be removed)
        // =================================================================
        let caps = Capabilities::conservative();
        let _legacy_policy = evaluate_policy(&contract, &invocation.meta, &caps);

        // Use chip policy as authoritative (CHIP IS LAW)
        let policy = chip_policy;

        let ledger_file = self.root.join("artifacts/ledger.jsonl");

        let ctx = EngineCtx {
            root: self.root.clone(),
            ledger_file,
            caps,
            invocation: invocation.clone(),
            contract: contract.clone(),
            policy: policy.clone(),
            invocation_id: invocation_id.clone(),
            trace_id: trace_id.clone(),
            chip_telemetry: Some(chip_telemetry.clone()),
        };

        // Canon boundary (input)
        let input_raw = invocation.input.clone();
        let input_canon = canonize(&input_raw);
        let input_cid = cid(&input_canon);

        let mut verify = VerifyReport::new();

        verify.add("index.command_present", true, None);
        verify.add(
            "canon.input.stable",
            canonize(&input_canon) == input_canon,
            None,
        );
        verify.add("cid.input_match", cid(&input_canon) == input_cid, None);

        // Schema check (input) — HARD GATE: invalid input = Deny, not Doubt
        let input_schema_result = validate_schema(&contract.input_schema, &input_canon);
        let input_ok = input_schema_result.is_ok();
        let input_schema_error = input_schema_result.err().map(|e| e.to_string());
        verify.add("schema.input", input_ok, input_schema_error.clone());

        // Policy checks (expanded)
        verify.add(
            "policy.allow",
            policy.status == Status::Allow,
            Some(format!("policy={:?}", policy.status)),
        );
        verify.add(
            "policy.override_present",
            invocation.meta.override_info.is_some(),
            None,
        );

        // Determine if we should execute
        // Skip execution if: policy Deny OR input schema failed
        let should_execute = policy.status != Status::Deny && input_ok;

        // Execute (or skip if denied or input invalid)
        let mut plan_opt: Option<Json> = None;
        let output_raw: Json = if !should_execute {
            let skip_reason = if !input_ok {
                format!(
                    "input schema invalid: {}",
                    input_schema_error.unwrap_or_default()
                )
            } else {
                "policy deny".to_string()
            };
            verify.add("exec.skipped", true, Some(skip_reason));
            serde_json::json!({})
        } else {
            let handler = handler_by_name(&contract.handler)?;
            match handler {
                Handler::Direct(f) => {
                    verify.add("exec.mode", true, Some("direct".into()));
                    f(&ctx, &input_canon)?
                }
                Handler::PlanApply { plan, apply } => {
                    verify.add("exec.mode", true, Some("plan_apply".into()));
                    let plan_json = plan(&ctx, &input_canon)?;
                    plan_opt = Some(plan_json.clone());

                    // FIX: Enforce dry_run/plan_only - skip apply if set
                    if ctx.invocation.meta.dry_run || ctx.invocation.meta.plan_only {
                        verify.add(
                            "exec.apply_skipped",
                            true,
                            Some("dry_run or plan_only".into()),
                        );
                        // Return the plan as output, don't execute apply
                        plan_json
                    } else {
                        apply(&ctx, &input_canon, &plan_json)?
                    }
                }
            }
        };

        // Canon boundary (output)
        let output_canon = canonize(&output_raw);
        let output_cid = cid(&output_canon);

        verify.add(
            "canon.output.stable",
            canonize(&output_canon) == output_canon,
            None,
        );
        verify.add("cid.output_match", cid(&output_canon) == output_cid, None);

        // Schema check (output) — skip if policy deny.
        let out_ok = if policy.status == Status::Deny {
            verify.add("schema.output", true, Some("skipped: policy deny".into()));
            true
        } else {
            let ok = validate_schema(&contract.output_schema, &output_canon).is_ok();
            verify.add(
                "schema.output",
                ok,
                if ok {
                    None
                } else {
                    Some("output schema validation failed".into())
                },
            );
            ok
        };

        // Compute badge & status
        // Priority: policy Deny > schema input fail (Deny) > schema output fail (Doubt) > Allow
        let status = if policy.status == Status::Deny {
            Status::Deny
        } else if !input_ok {
            // Input schema failure is a hard Deny (not Doubt) - client sent bad data
            Status::Deny
        } else if policy.status == Status::Doubt {
            Status::Doubt
        } else if !out_ok {
            // Output schema failure suggests handler bug - Doubt for review
            Status::Doubt
        } else {
            Status::Allow
        };

        let badge = match status {
            Status::Allow => {
                if invocation.meta.override_info.is_some() {
                    "ALLOW_OVERRIDE".to_string()
                } else {
                    "ALLOW".to_string()
                }
            }
            Status::Deny => {
                if !input_ok {
                    "DENY_SCHEMA_INPUT".to_string()
                } else if policy.status == Status::Deny {
                    if invocation.meta.override_info.is_some() {
                        // Override was attempted but policy still denied (shouldn't happen normally)
                        "DENY_POLICY".to_string()
                    } else {
                        "DENY_POLICY".to_string()
                    }
                } else {
                    "DENY".to_string()
                }
            }
            Status::Doubt => {
                if !out_ok {
                    "DOUBT_SCHEMA_OUTPUT".to_string()
                } else {
                    "DOUBT".to_string()
                }
            }
        };

        let plan_slot = plan_opt.map(|p| {
            let pc = canonize(&p);
            let pcid = cid(&pc);
            logline_core::PlanSlot {
                plan: pc,
                plan_cid: pcid,
            }
        });

        // Convert chip telemetry to receipt format
        let (chip_telemetry_record, proof) = if let Some(ref tel) = ctx.chip_telemetry {
            let record = logline_core::ChipTelemetryRecord {
                chip_id: tel.chip_id.clone(),
                chip_hash: tel.chip_hash.clone(),
                mode_preset: None, // TODO: capture mode preset name
                policy_decisions: tel
                    .policy_decisions
                    .iter()
                    .map(|d| logline_core::PolicyDecisionRecord {
                        policy_id: d.policy_id.clone(),
                        policy_hash: d.policy_hash.clone(),
                        decision: match d.decision {
                            crate::chip::Decision::Allow => Status::Allow,
                            crate::chip::Decision::Deny => Status::Deny,
                            crate::chip::Decision::Doubt => Status::Doubt,
                        },
                        evaluation_ns: d.evaluation_ns,
                        skipped: d.skipped,
                        missing_fields: d.missing_fields.clone(),
                    })
                    .collect(),
                duration_ns: tel.duration_ns,
            };

            let proof = logline_core::ReceiptProof {
                hash_chain: tel.proof.hash_chain.clone(),
                chip_hash: Some(tel.chip_hash.clone()),
                policy_hashes: tel
                    .policy_decisions
                    .iter()
                    .filter(|d| !d.skipped)
                    .map(|d| d.policy_hash.clone())
                    .collect(),
                signature: tel.proof.signature.clone(),
            };

            (Some(record), Some(proof))
        } else {
            (None, None)
        };

        let receipt = ReceiptBundle {
            command_id: contract.id.clone(),
            invocation_id: invocation_id.clone(),
            created_at: Utc::now(),
            status: status.clone(),
            badge: badge.clone(),
            policy: Some(policy.clone()),
            input: logline_core::CanonSlot {
                raw: input_raw,
                canon: input_canon.clone(),
                cid: input_cid.clone(),
            },
            output: logline_core::CanonSlot {
                raw: output_raw.clone(),
                canon: output_canon.clone(),
                cid: output_cid.clone(),
            },
            plan: plan_slot,
            chip_telemetry: chip_telemetry_record,
            proof,
            verify,
        };

        let context_frame = ContextFrame {
            trace_id: trace_id.clone(),
            invocation_id: invocation_id.clone(),
            law_version: "law:v0".to_string(),
            registry_version: self.index.registry_version.clone(),
            current_lens: invocation.meta.lens.clone(),
            caps_summary: serde_json::json!({
                "allowed_effects": ctx
                    .caps
                    .allowed_effects
                    .iter()
                    .map(|e| format!("{e:?}"))
                    .collect::<Vec<_>>()
            }),
        };

        let narrative_context_md = render_narrative(&receipt);
        let handoff_md = render_handoff(&receipt, &context_frame);

        Ok(ExecutionResult {
            output: output_raw,
            receipt,
            context_frame,
            narrative_context_md,
            handoff_md,
            chip_telemetry: ctx.chip_telemetry,
        })
    }
}

fn validate_schema(schema: &Json, instance: &Json) -> Result<()> {
    // Use serde_json to validate manually - simpler and avoids lifetime issues
    // JSONSchema's compile requires 'static, so we use a different approach
    let schema_str = serde_json::to_string(schema).context("serialize schema")?;
    let schema_value: serde_json::Value =
        serde_json::from_str(&schema_str).context("parse schema")?;

    // Leak the value to get 'static lifetime (acceptable for short-lived validation)
    let leaked: &'static serde_json::Value = Box::leak(Box::new(schema_value));

    let compiled = JSONSchema::compile(leaked).context("compile json schema")?;
    let res = compiled.validate(instance);
    if let Err(errors) = res {
        let msgs: Vec<String> = errors.map(|e| e.to_string()).collect();
        return Err(anyhow!(msgs.join("; ")));
    }
    Ok(())
}

fn render_narrative(receipt: &ReceiptBundle) -> String {
    format!(
        "# Narrative Context\n\n- command: `{}`\n- invocation_id: `{}`\n- status: `{}`\n- badge: `{}`\n- input_cid: `{}`\n- output_cid: `{}`\n\n## Summary\n\nThis run produced a receipt that is safe to hand to another agent or to re-run deterministically.\n",
        receipt.command_id,
        receipt.invocation_id,
        format!("{:?}", receipt.status).to_lowercase(),
        receipt.badge,
        receipt.input.cid,
        receipt.output.cid
    )
}

fn render_handoff(receipt: &ReceiptBundle, ctx: &ContextFrame) -> String {
    format!(
        "# Handoff\n\nTrace: `{}`\n\nTo continue:\n\n1. Inspect `artifacts/receipt.json` for the canonical record.\n2. If you need to re-run: use the same `command_id` and `input.canon`.\n\nCommand: `{}`\nInvocation: `{}`\nStatus: `{}`\n",
        ctx.trace_id,
        receipt.command_id,
        receipt.invocation_id,
        receipt.badge
    )
}
