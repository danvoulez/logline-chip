use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Allow,
    Deny,
    Doubt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ghost {
    #[serde(default)]
    pub missing_fields: Vec<String>,
    #[serde(default)]
    pub missing_evidence: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyVerdict {
    pub status: Status,
    #[serde(default)]
    pub reasons: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ghost: Option<Ghost>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub override_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanonSlot {
    pub raw: Json,
    pub canon: Json,
    pub cid: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanSlot {
    pub plan: Json,
    pub plan_cid: String,
}

/// Execution proof embedded in receipt
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceiptProof {
    /// Hash chain: input_cid → policy₁_decision → policy₂_decision → ... → output_cid
    pub hash_chain: Vec<String>,
    /// Chip hash that was executed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chip_hash: Option<String>,
    /// All policy hashes that were evaluated
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub policy_hashes: Vec<String>,
    /// Signature (optional, for signed receipts)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

/// Policy decision for telemetry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyDecisionRecord {
    pub policy_id: String,
    pub policy_hash: String,
    pub decision: Status,
    pub evaluation_ns: u64,
    #[serde(default)]
    pub skipped: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_fields: Vec<String>,
}

/// Chip telemetry embedded in receipt
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChipTelemetryRecord {
    pub chip_id: String,
    pub chip_hash: String,
    pub mode_preset: Option<String>,
    pub policy_decisions: Vec<PolicyDecisionRecord>,
    pub duration_ns: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceiptBundle {
    pub command_id: String,
    pub invocation_id: String,
    pub created_at: DateTime<Utc>,
    pub status: Status,
    pub badge: String,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub policy: Option<PolicyVerdict>,

    pub input: CanonSlot,
    pub output: CanonSlot,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<PlanSlot>,

    /// Chip execution telemetry
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chip_telemetry: Option<ChipTelemetryRecord>,

    /// Execution proof (hash chain)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proof: Option<ReceiptProof>,

    pub verify: crate::verify::VerifyReport,
}

impl ReceiptBundle {
    /// Compute the CID for this receipt (for ledger entry)
    pub fn compute_cid(&self) -> String {
        use json_atomic::{canonize, cid};

        let hashable = serde_json::json!({
            "command_id": self.command_id,
            "invocation_id": self.invocation_id,
            "status": format!("{:?}", self.status).to_lowercase(),
            "input_cid": self.input.cid,
            "output_cid": self.output.cid,
            "proof": self.proof,
        });

        cid(&canonize(&hashable))
    }

    /// Verify this receipt's proof matches the content
    pub fn verify_proof(&self) -> bool {
        let Some(proof) = &self.proof else {
            return true; // No proof to verify
        };

        // Verify hash chain starts with input_cid and ends with output_cid
        if proof.hash_chain.is_empty() {
            return false;
        }

        proof.hash_chain.first() == Some(&self.input.cid)
            && proof.hash_chain.last() == Some(&self.output.cid)
    }
}
