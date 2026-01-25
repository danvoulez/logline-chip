use crate::ast::*;
use json_atomic::canon_string;
use serde_json::Value as Json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const DEFAULT_VERSION: &str = "1.0.0-core";

fn sha256_hex(s: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(s.as_bytes());
    hex::encode(hasher.finalize())
}

fn deterministic_uuid(label: &str, canon: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(label.as_bytes());
    hasher.update(b"\n");
    hasher.update(canon.as_bytes());
    let digest = hasher.finalize();
    Uuid::new_v5(&Uuid::NAMESPACE_OID, &digest[..]).to_string()
}

fn canon_expr(expr: &Expression) -> Expression {
    match expr {
        Expression::Binary {
            operator,
            left,
            right,
        } => Expression::Binary {
            operator: operator.clone(),
            left: Box::new(canon_expr(left)),
            right: Box::new(canon_expr(right)),
        },
        Expression::Unary { operator, argument } => Expression::Unary {
            operator: operator.clone(),
            argument: Box::new(canon_expr(argument)),
        },
        Expression::FunctionCall {
            function,
            arguments,
        } => Expression::FunctionCall {
            function: function.trim().to_string(),
            arguments: arguments.iter().map(canon_expr).collect(),
        },
        Expression::ContextRef { path, fallback } => Expression::ContextRef {
            path: path.iter().map(|s| s.trim().to_string()).collect(),
            fallback: fallback.clone(),
        },
        Expression::Literal { value } => Expression::Literal {
            value: value.clone(),
        },
        Expression::Conditional {
            test,
            consequent,
            alternate,
        } => Expression::Conditional {
            test: Box::new(canon_expr(test)),
            consequent: Box::new(canon_expr(consequent)),
            alternate: Box::new(canon_expr(alternate)),
        },
    }
}

fn canon_param(p: &Parameter) -> Parameter {
    Parameter {
        name: p.name.trim().to_string(),
        ty: p.ty.clone(),
        required: p.required,
        default: p.default.clone(),
    }
}

fn canon_policy_bit(pb: &PolicyBit) -> PolicyBit {
    let mut params = pb.parameters.iter().map(canon_param).collect::<Vec<_>>();
    params.sort_by(|a, b| a.name.cmp(&b.name));

    let desc = pb.description.trim().to_string();
    let name = pb.name.trim().to_string();
    let condition = canon_expr(&pb.condition);

    // Compute a canonical dict (without id/source_hash) for determinism.
    let shape = serde_json::json!({
        "name": name,
        "description": desc,
        "parameters": params,
        "condition": condition,
        "fallback": pb.fallback,
        "version": pb.meta.version.clone()
    });
    let canon = canon_string(&shape);

    let id = deterministic_uuid("policy_bit", &canon);
    let source_hash = sha256_hex(&canon);

    PolicyBit {
        meta: TDLNNodeMeta {
            id,
            source_hash,
            version: if pb.meta.version.trim().is_empty() {
                DEFAULT_VERSION.to_string()
            } else {
                pb.meta.version.trim().to_string()
            },
        },
        name: pb.name.trim().to_string(),
        description: pb.description.trim().to_string(),
        parameters: params,
        condition,
        fallback: pb.fallback,
    }
}

/// Canonicalize a semantic unit (deterministic ordering + deterministic ids + hashes).
pub fn canonize_semantic_unit(unit: &SemanticUnit) -> SemanticUnit {
    let mut policies = unit
        .policies
        .iter()
        .map(canon_policy_bit)
        .collect::<Vec<_>>();
    policies.sort_by(|a, b| a.meta.id.cmp(&b.meta.id));

    let mut inputs = unit.inputs.iter().map(canon_param).collect::<Vec<_>>();
    inputs.sort_by(|a, b| a.name.cmp(&b.name));

    let mut outputs = unit.outputs.clone();
    outputs.sort_by(|a, b| a.name.cmp(&b.name));

    let shape = serde_json::json!({
        "name": unit.name.trim(),
        "description": unit.description.trim(),
        "policies": policies,
        "inputs": inputs,
        "outputs": outputs,
        "version": unit.meta.version.clone()
    });

    let canon = canon_string(&shape);
    let id = deterministic_uuid("semantic_unit", &canon);
    let source_hash = sha256_hex(&canon);

    SemanticUnit {
        meta: TDLNNodeMeta {
            id,
            source_hash,
            version: if unit.meta.version.trim().is_empty() {
                DEFAULT_VERSION.to_string()
            } else {
                unit.meta.version.trim().to_string()
            },
        },
        name: unit.name.trim().to_string(),
        description: unit.description.trim().to_string(),
        policies,
        inputs,
        outputs,
    }
}

/// Return the canonical JSON value for a semantic unit.
pub fn semantic_unit_canon_json(unit: &SemanticUnit) -> Json {
    let canon = canonize_semantic_unit(unit);
    serde_json::to_value(canon).unwrap_or(Json::Null)
}

/// Return the canonical hash (sha256 hex) for the semantic unit.
pub fn semantic_unit_hash(unit: &SemanticUnit) -> TDLNHash {
    let canon = semantic_unit_canon_json(unit);
    // Use our canon_string to guarantee stable key ordering.
    let s = canon_string(&canon);
    sha256_hex(&s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_order_insensitive() {
        let unit1 = SemanticUnit {
            meta: TDLNNodeMeta {
                id: "".into(),
                source_hash: "".into(),
                version: "".into(),
            },
            name: "x".into(),
            description: "".into(),
            policies: vec![
                PolicyBit {
                    meta: TDLNNodeMeta {
                        id: "".into(),
                        source_hash: "".into(),
                        version: "".into(),
                    },
                    name: "b".into(),
                    description: "".into(),
                    parameters: vec![],
                    condition: Expression::Literal {
                        value: Json::Bool(true),
                    },
                    fallback: false,
                },
                PolicyBit {
                    meta: TDLNNodeMeta {
                        id: "".into(),
                        source_hash: "".into(),
                        version: "".into(),
                    },
                    name: "a".into(),
                    description: "".into(),
                    parameters: vec![],
                    condition: Expression::Literal {
                        value: Json::Bool(true),
                    },
                    fallback: false,
                },
            ],
            inputs: vec![],
            outputs: vec![],
        };

        let mut unit2 = unit1.clone();
        unit2.policies.reverse();

        assert_eq!(semantic_unit_hash(&unit1), semantic_unit_hash(&unit2));
    }
}
