use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

pub type ContextPath = Vec<String>;
pub type TDLNHash = String;
pub type Version = String;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TDLNNodeMeta {
    pub id: String,
    pub source_hash: TDLNHash,
    pub version: Version,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamType {
    String,
    Number,
    Boolean,
    Context,
    Any,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Parameter {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: ParamType,
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<Json>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Expression {
    Binary {
        operator: BinaryOp,
        left: Box<Expression>,
        right: Box<Expression>,
    },
    Unary {
        operator: UnaryOp,
        argument: Box<Expression>,
    },
    FunctionCall {
        function: String,
        arguments: Vec<Expression>,
    },
    ContextRef {
        path: ContextPath,
        #[serde(skip_serializing_if = "Option::is_none")]
        fallback: Option<Json>,
    },
    Literal {
        value: Json,
    },
    Conditional {
        test: Box<Expression>,
        consequent: Box<Expression>,
        alternate: Box<Expression>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum BinaryOp {
    And,
    Or,
    Eq,
    Neq,
    Gt,
    Lt,
    Gte,
    Lte,
    In,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum UnaryOp {
    Not,
    Exists,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyBit {
    #[serde(flatten)]
    pub meta: TDLNNodeMeta,
    pub name: String,
    pub description: String,
    pub parameters: Vec<Parameter>,
    pub condition: Expression,
    pub fallback: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum CompositionType {
    Sequential,
    Parallel,
    Conditional,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "UPPERCASE")]
pub enum Aggregator {
    All,
    Any,
    Majority,
    Weighted { weights: Vec<f64>, threshold: f64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyComposition {
    #[serde(flatten)]
    pub meta: TDLNNodeMeta,
    pub composition_type: CompositionType,
    pub policies: Vec<PolicyBit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aggregator: Option<Aggregator>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputDefinition {
    pub name: String,
    pub description: String,
    pub source_policy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticUnit {
    #[serde(flatten)]
    pub meta: TDLNNodeMeta,
    pub name: String,
    pub description: String,
    pub policies: Vec<PolicyBit>,
    pub inputs: Vec<Parameter>,
    pub outputs: Vec<OutputDefinition>,
}
