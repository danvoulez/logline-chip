use crate::ast::{BinaryOp, Expression, PolicyBit, SemanticUnit, UnaryOp};
use serde_json::Value as Json;

fn truthy(v: &Json) -> bool {
    match v {
        Json::Bool(b) => *b,
        Json::Null => false,
        Json::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        Json::String(s) => !s.is_empty(),
        Json::Array(a) => !a.is_empty(),
        Json::Object(o) => !o.is_empty(),
    }
}

fn ctx_get(ctx: &Json, path: &[String]) -> Option<Json> {
    let mut cur = ctx;
    for seg in path {
        match cur {
            Json::Object(map) => {
                cur = map.get(seg)?;
            }
            _ => return None,
        }
    }
    Some(cur.clone())
}

pub fn eval_expr(expr: &Expression, ctx: &Json) -> Json {
    match expr {
        Expression::Literal { value } => value.clone(),
        Expression::ContextRef { path, fallback } => ctx_get(ctx, path)
            .or_else(|| fallback.clone())
            .unwrap_or(Json::Null),
        Expression::Unary { operator, argument } => {
            let a = eval_expr(argument, ctx);
            match operator {
                UnaryOp::Not => Json::Bool(!truthy(&a)),
                UnaryOp::Exists => Json::Bool(a != Json::Null),
            }
        }
        Expression::Binary {
            operator,
            left,
            right,
        } => {
            let l = eval_expr(left, ctx);
            let r = eval_expr(right, ctx);
            match operator {
                BinaryOp::And => Json::Bool(truthy(&l) && truthy(&r)),
                BinaryOp::Or => Json::Bool(truthy(&l) || truthy(&r)),
                BinaryOp::Eq => Json::Bool(l == r),
                BinaryOp::Neq => Json::Bool(l != r),
                BinaryOp::Gt | BinaryOp::Lt | BinaryOp::Gte | BinaryOp::Lte => {
                    let ln = l.as_f64();
                    let rn = r.as_f64();
                    match (ln, rn) {
                        (Some(a), Some(b)) => {
                            let ok = match operator {
                                BinaryOp::Gt => a > b,
                                BinaryOp::Lt => a < b,
                                BinaryOp::Gte => a >= b,
                                BinaryOp::Lte => a <= b,
                                _ => false,
                            };
                            Json::Bool(ok)
                        }
                        _ => Json::Bool(false),
                    }
                }
                BinaryOp::In => match r {
                    Json::Array(arr) => Json::Bool(arr.contains(&l)),
                    _ => Json::Bool(false),
                },
            }
        }
        Expression::FunctionCall {
            function,
            arguments,
        } => {
            let args: Vec<Json> = arguments.iter().map(|a| eval_expr(a, ctx)).collect();
            match function.as_str() {
                "string_length" => {
                    let s = args.first().and_then(|v| v.as_str()).unwrap_or("");
                    Json::Number((s.len() as i64).into())
                }
                _ => Json::Null,
            }
        }
        Expression::Conditional {
            test,
            consequent,
            alternate,
        } => {
            let t = eval_expr(test, ctx);
            if truthy(&t) {
                eval_expr(consequent, ctx)
            } else {
                eval_expr(alternate, ctx)
            }
        }
    }
}

pub fn eval_policy_bit(bit: &PolicyBit, ctx: &Json) -> bool {
    let v = eval_expr(&bit.condition, ctx);
    if v == Json::Null {
        bit.fallback
    } else {
        truthy(&v)
    }
}

/// Evaluate all policies in a semantic unit.
///
/// Returns a JSON object mapping `policy_id -> bool`.
pub fn eval_semantic_unit(unit: &SemanticUnit, ctx: &Json) -> Json {
    let mut out = serde_json::Map::new();
    for p in &unit.policies {
        out.insert(p.meta.id.clone(), Json::Bool(eval_policy_bit(p, ctx)));
    }
    Json::Object(out)
}
