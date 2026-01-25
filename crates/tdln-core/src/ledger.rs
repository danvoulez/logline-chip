use crate::{canonize_semantic_unit, semantic_unit_hash, TranslationProof};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub node_type: String,
    pub node_id: String,
    pub node_hash: String,
    pub timestamp: DateTime<Utc>,
    pub content: Json,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proof: Option<Json>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TDLNLedger {
    pub entries: Vec<LedgerEntry>,
}

impl TDLNLedger {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn append_semantic_unit(
        &mut self,
        unit: &crate::SemanticUnit,
        proof: Option<&TranslationProof>,
    ) -> LedgerEntry {
        let canon = canonize_semantic_unit(unit);
        let hash = semantic_unit_hash(&canon);
        let id = canon.meta.id.clone();

        let entry = LedgerEntry {
            node_type: "semantic_unit".into(),
            node_id: id,
            node_hash: hash,
            timestamp: Utc::now(),
            content: serde_json::to_value(&canon).unwrap_or(Json::Null),
            proof: proof.map(|p| serde_json::to_value(p).unwrap_or(Json::Null)),
        };

        self.entries.push(entry.clone());
        entry
    }

    /// Simple chain validation: re-hash semantic units and check stored hash.
    pub fn validate(&self) -> bool {
        for e in &self.entries {
            if e.node_type == "semantic_unit" {
                let unit: crate::SemanticUnit = match serde_json::from_value(e.content.clone()) {
                    Ok(v) => v,
                    Err(_) => return false,
                };
                let canon = canonize_semantic_unit(&unit);
                let hash = semantic_unit_hash(&canon);
                if hash != e.node_hash {
                    return false;
                }
            }
        }
        true
    }
}
