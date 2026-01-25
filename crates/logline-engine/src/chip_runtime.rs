//! Chip Runtime: Executes Semantic Chips
//!
//! This is the core of "Chip as Code" execution.
//! The runtime:
//! 1. Loads a Semantic Chip
//! 2. Configures it with a ChipMode (capabilities)
//! 3. Evaluates each PolicyBit against context
//! 4. Aggregates according to wiring
//! 5. Produces ChipTelemetry (receipt)

use crate::chip::*;
use anyhow::{anyhow, Result};
use chrono::Utc;
use json_atomic::{canonize, cid};
use serde_json::Value as Json;
use std::collections::HashMap;
use std::time::Instant;
use uuid::Uuid;

// =============================================================================
// Expression Evaluator
// =============================================================================

/// Evaluate an expression against a context
pub fn evaluate_expression(expr: &Expression, context: &Json) -> Result<Json> {
    match expr {
        Expression::Literal { value } => Ok(value.clone()),

        Expression::ContextRef { path, fallback } => {
            let mut current = context;
            for key in path {
                match current.get(key) {
                    Some(v) => current = v,
                    None => return Ok(fallback.clone().unwrap_or(Json::Null)),
                }
            }
            Ok(current.clone())
        }

        Expression::Binary {
            operator,
            left,
            right,
        } => {
            let left_val = evaluate_expression(left, context)?;
            let right_val = evaluate_expression(right, context)?;

            match operator {
                Operator::And => {
                    let l = as_bool(&left_val)?;
                    let r = as_bool(&right_val)?;
                    Ok(Json::Bool(l && r))
                }
                Operator::Or => {
                    let l = as_bool(&left_val)?;
                    let r = as_bool(&right_val)?;
                    Ok(Json::Bool(l || r))
                }
                Operator::Eq => Ok(Json::Bool(left_val == right_val)),
                Operator::Neq => Ok(Json::Bool(left_val != right_val)),
                Operator::Gt => {
                    let l = as_number(&left_val)?;
                    let r = as_number(&right_val)?;
                    Ok(Json::Bool(l > r))
                }
                Operator::Lt => {
                    let l = as_number(&left_val)?;
                    let r = as_number(&right_val)?;
                    Ok(Json::Bool(l < r))
                }
                Operator::Gte => {
                    let l = as_number(&left_val)?;
                    let r = as_number(&right_val)?;
                    Ok(Json::Bool(l >= r))
                }
                Operator::Lte => {
                    let l = as_number(&left_val)?;
                    let r = as_number(&right_val)?;
                    Ok(Json::Bool(l <= r))
                }
                Operator::In => {
                    if let Json::Array(arr) = &right_val {
                        Ok(Json::Bool(arr.contains(&left_val)))
                    } else {
                        Ok(Json::Bool(false))
                    }
                }
                _ => Err(anyhow!("Invalid binary operator: {operator:?}")),
            }
        }

        Expression::Unary { operator, argument } => {
            let arg_val = evaluate_expression(argument, context)?;

            match operator {
                Operator::Not => {
                    let b = as_bool(&arg_val)?;
                    Ok(Json::Bool(!b))
                }
                Operator::Exists => Ok(Json::Bool(!arg_val.is_null())),
                _ => Err(anyhow!("Invalid unary operator: {operator:?}")),
            }
        }

        Expression::FunctionCall {
            function,
            arguments,
        } => {
            let args: Result<Vec<_>> = arguments
                .iter()
                .map(|a| evaluate_expression(a, context))
                .collect();
            let args = args?;

            match function.as_str() {
                "length" => {
                    if let Some(s) = args.first().and_then(|v| v.as_str()) {
                        Ok(Json::Number(s.len().into()))
                    } else if let Some(arr) = args.first().and_then(|v| v.as_array()) {
                        Ok(Json::Number(arr.len().into()))
                    } else {
                        Ok(Json::Number(0.into()))
                    }
                }
                "is_string" => Ok(Json::Bool(
                    args.first().map(|v| v.is_string()).unwrap_or(false),
                )),
                "is_number" => Ok(Json::Bool(
                    args.first().map(|v| v.is_number()).unwrap_or(false),
                )),
                _ => Err(anyhow!("Unknown function: {function}")),
            }
        }

        Expression::Conditional {
            test,
            consequent,
            alternate,
        } => {
            let test_val = evaluate_expression(test, context)?;
            if as_bool(&test_val)? {
                evaluate_expression(consequent, context)
            } else {
                evaluate_expression(alternate, context)
            }
        }
    }
}

fn as_bool(val: &Json) -> Result<bool> {
    match val {
        Json::Bool(b) => Ok(*b),
        Json::Null => Ok(false),
        Json::Number(n) => Ok(n.as_f64().map(|f| f != 0.0).unwrap_or(false)),
        Json::String(s) => Ok(!s.is_empty()),
        Json::Array(a) => Ok(!a.is_empty()),
        Json::Object(o) => Ok(!o.is_empty()),
    }
}

fn as_number(val: &Json) -> Result<f64> {
    match val {
        Json::Number(n) => n.as_f64().ok_or_else(|| anyhow!("Invalid number")),
        Json::String(s) => s
            .parse::<f64>()
            .map_err(|_| anyhow!("Cannot parse as number: {s}")),
        Json::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
        _ => Err(anyhow!("Cannot convert to number: {val:?}")),
    }
}

// =============================================================================
// Policy Bit Evaluation
// =============================================================================

/// Evaluate a single policy bit
/// Returns (Decision, Option<error>, Option<missing_fields>)
pub fn evaluate_policy_bit(policy: &PolicyBit, context: &Json, mode: &ChipMode) -> PolicyDecision {
    let start = Instant::now();

    // 1. Check if policy is active in current mode
    if !mode.is_policy_active(&policy.id) {
        return PolicyDecision {
            policy_id: policy.id.clone(),
            policy_hash: policy.hash.clone().unwrap_or_default(),
            decision: Decision::Allow, // Inactive policies don't block
            evaluation_ns: start.elapsed().as_nanos() as u64,
            error: None,
            skipped: true,
            missing_fields: vec![],
        };
    }

    // 2. Check required fields → Doubt if missing
    let missing_fields = policy.check_required_fields(context);
    if !missing_fields.is_empty() {
        return PolicyDecision {
            policy_id: policy.id.clone(),
            policy_hash: policy.hash.clone().unwrap_or_default(),
            decision: Decision::Doubt,
            evaluation_ns: start.elapsed().as_nanos() as u64,
            error: Some(format!("Missing required fields: {missing_fields:?}")),
            skipped: false,
            missing_fields: missing_fields.into_iter().map(|p| p.join(".")).collect(),
        };
    }

    // 3. Evaluate the condition
    let (decision, error) = match evaluate_expression(&policy.condition, context) {
        Ok(result) => {
            let b = as_bool(&result).unwrap_or(false);
            if b {
                (Decision::Allow, None)
            } else {
                (Decision::Deny, None)
            }
        }
        Err(e) => {
            // Evaluation failed, use fallback
            (policy.fallback, Some(e.to_string()))
        }
    };

    let elapsed = start.elapsed().as_nanos() as u64;

    PolicyDecision {
        policy_id: policy.id.clone(),
        policy_hash: policy.hash.clone().unwrap_or_default(),
        decision,
        evaluation_ns: elapsed,
        error,
        skipped: false,
        missing_fields: vec![],
    }
}

// =============================================================================
// Wiring Aggregation
// =============================================================================

/// Aggregate policy decisions according to wiring
pub fn aggregate_decisions(wiring: &Wiring, decisions: &[PolicyDecision]) -> Decision {
    let decision_map: HashMap<_, _> = decisions
        .iter()
        .map(|d| (d.policy_id.clone(), d.decision))
        .collect();

    match wiring {
        Wiring::All { policies } => {
            let relevant: Vec<_> = policies
                .iter()
                .filter_map(|id| decision_map.get(id))
                .collect();

            if relevant.iter().all(|d| **d == Decision::Allow) {
                Decision::Allow
            } else if relevant.iter().any(|d| **d == Decision::Doubt) {
                Decision::Doubt
            } else {
                Decision::Deny
            }
        }

        Wiring::Any { policies } => {
            let relevant: Vec<_> = policies
                .iter()
                .filter_map(|id| decision_map.get(id))
                .collect();

            if relevant.iter().any(|d| **d == Decision::Allow) {
                Decision::Allow
            } else if relevant.iter().any(|d| **d == Decision::Doubt) {
                Decision::Doubt
            } else {
                Decision::Deny
            }
        }

        Wiring::Sequential { policies } => {
            for policy_id in policies {
                if let Some(decision) = decision_map.get(policy_id) {
                    match decision {
                        Decision::Deny => return Decision::Deny,
                        Decision::Doubt => return Decision::Doubt,
                        Decision::Allow => continue,
                    }
                }
            }
            Decision::Allow
        }

        Wiring::Majority { policies } => {
            let relevant: Vec<_> = policies
                .iter()
                .filter_map(|id| decision_map.get(id))
                .collect();

            let allow_count = relevant.iter().filter(|d| ***d == Decision::Allow).count();
            let total = relevant.len();

            if allow_count > total / 2 {
                Decision::Allow
            } else if relevant.iter().any(|d| **d == Decision::Doubt) {
                Decision::Doubt
            } else {
                Decision::Deny
            }
        }

        Wiring::Weighted {
            policies,
            weights,
            threshold,
        } => {
            let mut weighted_sum = 0.0;

            for (policy_id, weight) in policies.iter().zip(weights.iter()) {
                if let Some(Decision::Allow) = decision_map.get(policy_id) {
                    weighted_sum += weight;
                }
            }

            if weighted_sum >= *threshold {
                Decision::Allow
            } else {
                Decision::Deny
            }
        }

        Wiring::Graph {
            nodes, aggregator, ..
        } => {
            let relevant: Vec<_> = nodes.iter().filter_map(|id| decision_map.get(id)).collect();

            match aggregator {
                Aggregator::All => {
                    if relevant.iter().all(|d| **d == Decision::Allow) {
                        Decision::Allow
                    } else {
                        Decision::Deny
                    }
                }
                Aggregator::Any => {
                    if relevant.iter().any(|d| **d == Decision::Allow) {
                        Decision::Allow
                    } else {
                        Decision::Deny
                    }
                }
                Aggregator::Majority => {
                    let allow_count = relevant.iter().filter(|d| ***d == Decision::Allow).count();
                    if allow_count > relevant.len() / 2 {
                        Decision::Allow
                    } else {
                        Decision::Deny
                    }
                }
                Aggregator::First => relevant.first().map(|d| **d).unwrap_or(Decision::Deny),
                Aggregator::Last => relevant.last().map(|d| **d).unwrap_or(Decision::Deny),
            }
        }
    }
}

// =============================================================================
// Chip Runtime
// =============================================================================

/// The Chip Runtime executes Semantic Chips and produces telemetry
pub struct ChipRuntime {
    /// Loaded chips
    chips: HashMap<String, SemanticChip>,

    /// Default mode
    default_mode: ChipMode,
}

impl ChipRuntime {
    pub fn new() -> Self {
        Self {
            chips: HashMap::new(),
            default_mode: ChipMode::conservative(),
        }
    }

    /// Load a chip into the runtime
    pub fn load_chip(&mut self, chip: SemanticChip) {
        self.chips.insert(chip.id.clone(), chip);
    }

    /// Get a loaded chip
    pub fn get_chip(&self, chip_id: &str) -> Option<&SemanticChip> {
        self.chips.get(chip_id)
    }

    /// Set default mode
    pub fn set_default_mode(&mut self, mode: ChipMode) {
        self.default_mode = mode;
    }

    /// Execute a chip with given input
    pub fn execute(
        &self,
        chip_id: &str,
        input: Json,
        mode: Option<ChipMode>,
    ) -> Result<ChipTelemetry> {
        let start = Instant::now();
        let chip = self
            .chips
            .get(chip_id)
            .ok_or_else(|| anyhow!("Chip not found: {chip_id}"))?;

        let mode = mode.unwrap_or_else(|| self.default_mode.clone());

        // 1. Check if mode allows required effects
        if !mode.allows_all(&chip.required_effects) {
            let missing: Vec<_> = chip
                .required_effects
                .iter()
                .filter(|e| !mode.allows(**e))
                .collect();

            return Ok(ChipTelemetry::denied(
                chip,
                mode,
                input,
                format!("Effects not allowed: {missing:?}"),
            ));
        }

        // 2. Canonicalize input
        let input_canon = canonize(&input);
        let input_cid = cid(&input_canon);

        // 3. Evaluate each policy bit
        let mut policy_decisions = Vec::new();
        let mut hash_chain = vec![input_cid.clone()];

        for policy in &chip.policies {
            let decision = evaluate_policy_bit(policy, &input_canon, &mode);

            // Add to hash chain (including decision details for reproducibility)
            let decision_hash = cid(&canonize(&serde_json::json!({
                "policy": policy.id,
                "decision": decision.decision,
                "skipped": decision.skipped,
                "input_cid": input_cid,
            })));
            hash_chain.push(decision_hash);

            policy_decisions.push(decision);
        }

        // 4. Aggregate according to wiring
        let final_decision = aggregate_decisions(&chip.wiring, &policy_decisions);

        // 5. Generate output
        let output = serde_json::json!({
            "chip_id": chip.id,
            "decision": final_decision,
            "policy_count": policy_decisions.len(),
        });
        let output_canon = canonize(&output);
        let output_cid = cid(&output_canon);
        hash_chain.push(output_cid.clone());

        // 6. Create ghost if Doubt (with REAL missing fields, not policy IDs)
        let ghost = if final_decision == Decision::Doubt {
            // Collect actual missing fields from all Doubt decisions
            let all_missing_fields: Vec<_> = policy_decisions
                .iter()
                .filter(|d| d.decision == Decision::Doubt)
                .flat_map(|d| d.missing_fields.clone())
                .collect();

            let doubt_policies: Vec<_> = policy_decisions
                .iter()
                .filter(|d| d.decision == Decision::Doubt || d.error.is_some())
                .map(|d| d.policy_id.clone())
                .collect();

            // Generate resolution hint based on what's missing
            let resolution_hint = if !all_missing_fields.is_empty() {
                Some(format!(
                    "Provide missing fields: {}",
                    all_missing_fields.join(", ")
                ))
            } else if !doubt_policies.is_empty() {
                Some(format!("Review policies: {}", doubt_policies.join(", ")))
            } else {
                Some("Review input data for completeness".to_string())
            };

            Some(Ghost {
                id: Uuid::new_v4().to_string(),
                reason: if !all_missing_fields.is_empty() {
                    "Required fields missing from input".to_string()
                } else {
                    "Policy evaluation resulted in doubt".to_string()
                },
                missing_fields: all_missing_fields,
                missing_evidence: doubt_policies,
                resolution_hint,
            })
        } else {
            None
        };

        let duration = start.elapsed().as_nanos() as u64;

        // 7. Build telemetry
        Ok(ChipTelemetry {
            chip_id: chip.id.clone(),
            chip_hash: chip.hash.clone().unwrap_or_default(),
            mode,
            input: CanonSlot {
                raw: input,
                canon: input_canon,
                cid: input_cid,
            },
            policy_decisions,
            output: CanonSlot {
                raw: output.clone(),
                canon: output_canon,
                cid: output_cid,
            },
            decision: final_decision,
            ghost,
            proof: ExecutionProof {
                hash_chain,
                signature: None,
            },
            timestamp: Utc::now().to_rfc3339(),
            duration_ns: duration,
        })
    }
}

impl Default for ChipRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl ChipTelemetry {
    /// Create a denied telemetry (for mode violations)
    fn denied(chip: &SemanticChip, mode: ChipMode, input: Json, reason: String) -> Self {
        let input_canon = canonize(&input);
        let input_cid = cid(&input_canon);

        let output = serde_json::json!({
            "error": reason,
            "decision": "deny",
        });
        let output_canon = canonize(&output);
        let output_cid = cid(&output_canon);

        ChipTelemetry {
            chip_id: chip.id.clone(),
            chip_hash: chip.hash.clone().unwrap_or_default(),
            mode,
            input: CanonSlot {
                raw: input,
                canon: input_canon.clone(),
                cid: input_cid.clone(),
            },
            policy_decisions: vec![],
            output: CanonSlot {
                raw: output,
                canon: output_canon,
                cid: output_cid.clone(),
            },
            decision: Decision::Deny,
            ghost: None,
            proof: ExecutionProof {
                hash_chain: vec![input_cid, output_cid],
                signature: None,
            },
            timestamp: Utc::now().to_rfc3339(),
            duration_ns: 0,
        }
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn premium_download_chip() -> SemanticChip {
        let is_premium = PolicyBit::new("is_premium", "User is premium")
            .condition(Expression::eq(
                Expression::context(&["user", "account_type"]),
                Expression::literal("premium"),
            ))
            .build();

        let has_quota = PolicyBit::new("has_quota", "Has download quota")
            .condition(Expression::gt(
                Expression::context(&["user", "download_quota"]),
                Expression::literal(0),
            ))
            .build();

        let file_allowed = PolicyBit::new("file_allowed", "File not restricted")
            .condition(Expression::not(Expression::context(&[
                "file",
                "is_restricted",
            ])))
            .build();

        SemanticChip::builder("premium_download")
            .name("Premium Download Policy")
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
            .build()
    }

    #[test]
    fn test_execute_chip_allow() {
        let chip = premium_download_chip();

        let mut runtime = ChipRuntime::new();
        runtime.load_chip(chip);

        let input = serde_json::json!({
            "user": {
                "account_type": "premium",
                "download_quota": 10,
            },
            "file": {
                "is_restricted": false,
            }
        });

        let telemetry = runtime.execute("premium_download", input, None).unwrap();

        assert_eq!(telemetry.decision, Decision::Allow);
        assert_eq!(telemetry.policy_decisions.len(), 3);
        assert!(telemetry
            .policy_decisions
            .iter()
            .all(|d| d.decision == Decision::Allow));
    }

    #[test]
    fn test_execute_chip_deny_not_premium() {
        let chip = premium_download_chip();

        let mut runtime = ChipRuntime::new();
        runtime.load_chip(chip);

        let input = serde_json::json!({
            "user": {
                "account_type": "basic",
                "download_quota": 10,
            },
            "file": {
                "is_restricted": false,
            }
        });

        let telemetry = runtime.execute("premium_download", input, None).unwrap();

        assert_eq!(telemetry.decision, Decision::Deny);

        // is_premium should be Deny
        let is_premium = telemetry
            .policy_decisions
            .iter()
            .find(|d| d.policy_id == "is_premium")
            .unwrap();
        assert_eq!(is_premium.decision, Decision::Deny);
    }

    #[test]
    fn test_execute_chip_deny_no_quota() {
        let chip = premium_download_chip();

        let mut runtime = ChipRuntime::new();
        runtime.load_chip(chip);

        let input = serde_json::json!({
            "user": {
                "account_type": "premium",
                "download_quota": 0,
            },
            "file": {
                "is_restricted": false,
            }
        });

        let telemetry = runtime.execute("premium_download", input, None).unwrap();

        assert_eq!(telemetry.decision, Decision::Deny);
    }

    #[test]
    fn test_execute_chip_deny_restricted() {
        let chip = premium_download_chip();

        let mut runtime = ChipRuntime::new();
        runtime.load_chip(chip);

        let input = serde_json::json!({
            "user": {
                "account_type": "premium",
                "download_quota": 10,
            },
            "file": {
                "is_restricted": true,
            }
        });

        let telemetry = runtime.execute("premium_download", input, None).unwrap();

        assert_eq!(telemetry.decision, Decision::Deny);
    }

    #[test]
    fn test_chip_mode_blocks_effects() {
        let mut chip = premium_download_chip();
        chip.required_effects = vec![Effect::Network]; // Requires network

        let mut runtime = ChipRuntime::new();
        runtime.load_chip(chip);

        let input = serde_json::json!({
            "user": { "account_type": "premium", "download_quota": 10 },
            "file": { "is_restricted": false }
        });

        // Conservative mode doesn't allow Network
        let telemetry = runtime
            .execute("premium_download", input, Some(ChipMode::conservative()))
            .unwrap();

        assert_eq!(telemetry.decision, Decision::Deny);
    }

    #[test]
    fn test_telemetry_has_hash_chain() {
        let chip = premium_download_chip();

        let mut runtime = ChipRuntime::new();
        runtime.load_chip(chip);

        let input = serde_json::json!({
            "user": { "account_type": "premium", "download_quota": 10 },
            "file": { "is_restricted": false }
        });

        let telemetry = runtime.execute("premium_download", input, None).unwrap();

        // Hash chain: input + 3 policies + output = 5 hashes
        assert_eq!(telemetry.proof.hash_chain.len(), 5);
        assert!(!telemetry.proof.hash_chain[0].is_empty()); // input CID
    }

    #[test]
    fn test_or_wiring() {
        let admin = PolicyBit::new("is_admin", "Is admin")
            .condition(Expression::eq(
                Expression::context(&["user", "role"]),
                Expression::literal("admin"),
            ))
            .build();

        let beta_tester = PolicyBit::new("is_beta", "Is beta tester")
            .condition(Expression::eq(
                Expression::context(&["user", "group"]),
                Expression::literal("beta"),
            ))
            .build();

        let chip = SemanticChip::builder("beta_access")
            .policy(admin)
            .policy(beta_tester)
            .wiring(Wiring::Any {
                policies: vec!["is_admin".to_string(), "is_beta".to_string()],
            })
            .build();

        let mut runtime = ChipRuntime::new();
        runtime.load_chip(chip);

        // Neither admin nor beta -> Deny
        let input1 = serde_json::json!({ "user": { "role": "user", "group": "standard" } });
        let t1 = runtime.execute("beta_access", input1, None).unwrap();
        assert_eq!(t1.decision, Decision::Deny);

        // Admin -> Allow
        let input2 = serde_json::json!({ "user": { "role": "admin", "group": "standard" } });
        let t2 = runtime.execute("beta_access", input2, None).unwrap();
        assert_eq!(t2.decision, Decision::Allow);

        // Beta -> Allow
        let input3 = serde_json::json!({ "user": { "role": "user", "group": "beta" } });
        let t3 = runtime.execute("beta_access", input3, None).unwrap();
        assert_eq!(t3.decision, Decision::Allow);
    }

    // =========================================================================
    // ENFORCEMENT TESTS: active_policies, scopes, Doubt
    // =========================================================================

    #[test]
    fn test_active_policies_whitelist() {
        // Chip with two policies
        let admin = PolicyBit::new("is_admin", "Is admin")
            .condition(Expression::eq(
                Expression::context(&["user", "role"]),
                Expression::literal("admin"),
            ))
            .build();

        let verified = PolicyBit::new("is_verified", "Is verified")
            .condition(Expression::eq(
                Expression::context(&["user", "verified"]),
                Expression::literal(true),
            ))
            .build();

        let chip = SemanticChip::builder("access")
            .policy(admin)
            .policy(verified)
            .wiring(Wiring::All {
                policies: vec!["is_admin".to_string(), "is_verified".to_string()],
            })
            .build();

        let mut runtime = ChipRuntime::new();
        runtime.load_chip(chip);

        // Input: not admin, but verified
        let input = serde_json::json!({
            "user": { "role": "user", "verified": true }
        });

        // Default mode (all policies active) -> Deny (not admin)
        let t1 = runtime.execute("access", input.clone(), None).unwrap();
        assert_eq!(t1.decision, Decision::Deny);

        // Mode with only is_verified active -> Allow (is_admin skipped)
        let mut mode = ChipMode::conservative();
        mode.active_policies.insert("is_verified".to_string());

        let t2 = runtime.execute("access", input, Some(mode)).unwrap();
        assert_eq!(t2.decision, Decision::Allow);

        // Check that is_admin was skipped
        let admin_decision = t2
            .policy_decisions
            .iter()
            .find(|d| d.policy_id == "is_admin")
            .unwrap();
        assert!(admin_decision.skipped);
    }

    #[test]
    fn test_scope_permits() {
        let scope = Scope {
            allow: vec!["./artifacts/**".to_string(), "/tmp/logline-*".to_string()],
            deny: vec!["**/.git/**".to_string()],
        };

        // Allowed
        assert!(scope.permits("./artifacts/receipt.json"));
        assert!(scope.permits("./artifacts/deep/nested/file.json"));
        assert!(scope.permits("/tmp/logline-123"));

        // Denied (in deny list)
        assert!(!scope.permits("./artifacts/.git/config"));
        assert!(!scope.permits("/home/.git/config"));

        // Not in allow list
        assert!(!scope.permits("/etc/passwd"));
        assert!(!scope.permits("./src/main.rs"));
    }

    #[test]
    fn test_mode_permits_with_scope() {
        let mut mode = ChipMode::conservative();
        mode.enabled_effects.insert(Effect::Filesystem);
        mode.scopes.insert(
            Effect::Filesystem,
            Scope {
                allow: vec!["./artifacts/**".to_string()],
                deny: vec![],
            },
        );

        // Effect enabled + in scope -> allowed
        assert!(mode.permits(Effect::Filesystem, Some("./artifacts/test.json")));

        // Effect enabled + NOT in scope -> denied
        assert!(!mode.permits(Effect::Filesystem, Some("/etc/passwd")));

        // Effect NOT enabled -> denied
        assert!(!mode.permits(Effect::Network, Some("https://example.com")));
    }

    #[test]
    fn test_doubt_on_missing_required_field() {
        // Policy with required field
        let policy = PolicyBit::new("check_tier", "Check user tier")
            .condition(Expression::eq(
                Expression::context(&["user", "tier"]),
                Expression::literal("premium"),
            ))
            .requires(&["user", "tier"]) // REQUIRED
            .build();

        let chip = SemanticChip::builder("tier_check").policy(policy).build();

        let mut runtime = ChipRuntime::new();
        runtime.load_chip(chip);

        // Input WITHOUT required field -> Doubt
        let input = serde_json::json!({
            "user": { "name": "Alice" } // NO tier field
        });

        let telemetry = runtime.execute("tier_check", input, None).unwrap();

        assert_eq!(telemetry.decision, Decision::Doubt);
        assert!(telemetry.ghost.is_some());

        let ghost = telemetry.ghost.unwrap();
        assert!(ghost.missing_fields.contains(&"user.tier".to_string()));
        assert!(ghost.resolution_hint.is_some());
        assert!(ghost.resolution_hint.unwrap().contains("user.tier"));
    }

    #[test]
    fn test_doubt_does_not_panic() {
        // Policy that will fail evaluation
        let policy = PolicyBit::new("bad_policy", "Will fail")
            .condition(Expression::gt(
                Expression::context(&["value"]),
                Expression::literal("not a number"), // Will cause type error
            ))
            .fallback(Decision::Doubt) // Use Doubt as fallback
            .build();

        let chip = SemanticChip::builder("bad_chip").policy(policy).build();

        let mut runtime = ChipRuntime::new();
        runtime.load_chip(chip);

        let input = serde_json::json!({ "value": 42 });

        // Should NOT panic, should return Doubt
        let telemetry = runtime.execute("bad_chip", input, None).unwrap();
        assert_eq!(telemetry.decision, Decision::Doubt);
    }

    #[test]
    fn test_mode_presets() {
        let conservative = ChipMode::from_preset(ModePreset::Conservative);
        assert!(conservative.allows(Effect::Read));
        assert!(!conservative.allows(Effect::Write));
        assert!(!conservative.allows(Effect::Network));

        let dev = ChipMode::from_preset(ModePreset::Dev);
        assert!(dev.allows(Effect::Write));
        assert!(dev.allows(Effect::Filesystem));
        assert!(!dev.allows(Effect::Network)); // Dev doesn't have network by default

        let ci = ChipMode::from_preset(ModePreset::Ci);
        assert!(ci.allows(Effect::Network));

        let danger = ChipMode::from_preset(ModePreset::DangerAll);
        assert!(danger.allows(Effect::Process));
        assert!(danger.allows(Effect::Wasm));
    }

    #[test]
    fn test_public_safe_mode() {
        let conservative = ChipMode::conservative();
        assert!(conservative.is_public_safe());

        let dev = ChipMode::dev();
        assert!(dev.is_public_safe()); // No Process/Wasm

        let mut danger = ChipMode::danger_all();
        assert!(!danger.is_public_safe()); // Has Process/Wasm

        // Even with Process removed, Wasm still makes it unsafe
        danger.enabled_effects.remove(&Effect::Process);
        assert!(!danger.is_public_safe());
    }

    #[test]
    fn test_hash_chain_reproducibility() {
        let chip = premium_download_chip();

        let mut runtime = ChipRuntime::new();
        runtime.load_chip(chip);

        let input = serde_json::json!({
            "user": { "account_type": "premium", "download_quota": 10 },
            "file": { "is_restricted": false }
        });

        // Execute twice with same input
        let t1 = runtime
            .execute("premium_download", input.clone(), None)
            .unwrap();
        let t2 = runtime.execute("premium_download", input, None).unwrap();

        // Hash chains should be identical (deterministic)
        assert_eq!(t1.proof.hash_chain, t2.proof.hash_chain);
        assert_eq!(t1.input.cid, t2.input.cid);
        assert_eq!(t1.output.cid, t2.output.cid);
    }

    #[test]
    fn test_telemetry_includes_all_decisions() {
        let chip = premium_download_chip();

        let mut runtime = ChipRuntime::new();
        runtime.load_chip(chip);

        let input = serde_json::json!({
            "user": { "account_type": "basic", "download_quota": 0 },
            "file": { "is_restricted": true }
        });

        let telemetry = runtime.execute("premium_download", input, None).unwrap();

        // All 3 policies should have decisions
        assert_eq!(telemetry.policy_decisions.len(), 3);

        // All should be Deny (user is basic, no quota, file restricted)
        for d in &telemetry.policy_decisions {
            assert_eq!(d.decision, Decision::Deny);
            assert!(d.evaluation_ns > 0); // Should have timing
        }
    }
}
