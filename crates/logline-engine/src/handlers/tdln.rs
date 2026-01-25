use anyhow::{anyhow, Result};
use serde_json::Value as Json;

use crate::engine::EngineCtx;
use tdln_core::{
    canonize_semantic_unit, parse_dsl, semantic_unit_hash, Expression, OutputDefinition, ParamType,
    Parameter, PolicyBit, SemanticUnit, TDLNNodeMeta,
};
use tdln_core::{ProofStep, TranslationProof};

pub fn tdln_translate(_ctx: &EngineCtx, input: &Json) -> Result<Json> {
    let text = input
        .get("text")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("missing text"))?;
    let format = input
        .get("format")
        .and_then(|v| v.as_str())
        .unwrap_or("dsl");

    let expr: Expression = match format {
        "dsl" => parse_dsl(text).map_err(|e| anyhow!("dsl parse error: {e}"))?,
        "nl" => {
            // For now: extremely conservative NL fallback. We don't pretend to "understand" NL; we just wrap as literal.
            // You can replace this with a real translator later.
            Expression::Literal {
                value: Json::String(text.to_string()),
            }
        }
        other => return Err(anyhow!("unsupported format: {other}")),
    };

    let policy = PolicyBit {
        meta: TDLNNodeMeta {
            id: "".into(),
            source_hash: "".into(),
            version: "".into(),
        },
        name: "translated_policy".into(),
        description: "Generated from tdln.translate".into(),
        parameters: vec![Parameter {
            name: "context".into(),
            ty: ParamType::Context,
            required: true,
            default: None,
        }],
        condition: expr,
        fallback: false,
    };

    let unit = SemanticUnit {
        meta: TDLNNodeMeta {
            id: "".into(),
            source_hash: "".into(),
            version: "".into(),
        },
        name: "Translated Unit".into(),
        description: "TDLN core semantic unit".into(),
        policies: vec![policy],
        inputs: vec![],
        outputs: vec![OutputDefinition {
            name: "result".into(),
            description: "Result of translated policy".into(),
            source_policy: "translated_policy".into(),
        }],
    };

    let canon = canonize_semantic_unit(&unit);
    let core_hash = semantic_unit_hash(&canon);

    let proof = TranslationProof::new(
        text,
        match format {
            "dsl" => "dsl:v0",
            _ => "nl:v0",
        },
        vec![
            ProofStep {
                index: 0,
                rule: "ingest".into(),
                note: "Accepted source text".into(),
            },
            ProofStep {
                index: 1,
                rule: "parse".into(),
                note: format!("Parsed format={format}"),
            },
            ProofStep {
                index: 2,
                rule: "canon".into(),
                note: "Canonicalized semantic unit".into(),
            },
        ],
    );

    let semantic_unit_json = serde_json::to_value(&canon).unwrap_or(Json::Null);
    let proof_json = serde_json::to_value(&proof).unwrap_or(Json::Null);

    Ok(serde_json::json!({
        "ok": true,
        "core_hash": core_hash,
        "semantic_unit": semantic_unit_json,
        "proof": proof_json
    }))
}
