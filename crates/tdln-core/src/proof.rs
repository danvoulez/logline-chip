use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

fn sha256_hex(s: &str) -> String {
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    hex::encode(h.finalize())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofStep {
    pub index: usize,
    pub rule: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationProof {
    pub proof_id: String,
    pub created_at: DateTime<Utc>,
    pub source_text: String,
    pub source_hash: String,
    pub method: String,
    pub steps: Vec<ProofStep>,
}

impl TranslationProof {
    pub fn new(source_text: &str, method: &str, steps: Vec<ProofStep>) -> Self {
        let source_hash = sha256_hex(source_text);
        Self {
            proof_id: Uuid::new_v4().to_string(),
            created_at: Utc::now(),
            source_text: source_text.to_string(),
            source_hash,
            method: method.to_string(),
            steps,
        }
    }
}
