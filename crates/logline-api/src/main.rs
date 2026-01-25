use anyhow::Context;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::Value as JsonValue;
use std::{
    collections::HashMap,
    convert::Infallible,
    net::SocketAddr,
    sync::{Arc, Mutex},
};
use tokio::sync::broadcast;
use tokio_stream::{wrappers::BroadcastStream, StreamExt};
use uuid::Uuid;

use logline_engine::Engine;

mod generated_api {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../generated/api_routes.rs"
    ));
}
mod generated_mcp {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../generated/mcp_tools.rs"
    ));
}

#[derive(Clone)]
struct AppState {
    engine: Engine,
    api_map: Vec<(String, String, String)>,
    tool_map: Vec<(String, String)>,
    sessions: Arc<Mutex<HashMap<String, broadcast::Sender<String>>>>,
}

#[derive(Debug, Deserialize)]
struct DispatchQuery {
    #[serde(default)]
    override_reason: Option<String>,
}

async fn health(State(st): State<AppState>) -> impl IntoResponse {
    let body = serde_json::json!({
        "ok": true,
        "registry_version": st.engine.index.registry_version,
        "commands": st.engine.index.commands.len()
    });
    (StatusCode::OK, Json(body))
}

#[derive(Debug, Deserialize)]
struct DispatchBody {
    command_id: String,
    input: JsonValue,
    #[serde(default)]
    meta: logline_core::InvocationMeta,
}

async fn dispatch(
    State(st): State<AppState>,
    Query(q): Query<DispatchQuery>,
    Json(body): Json<DispatchBody>,
) -> Response {
    let mut inv = logline_core::Invocation::new(body.command_id, body.input);
    inv.meta = body.meta;
    if let Some(r) = q.override_reason {
        inv.meta.override_info = Some(logline_core::OverrideInfo {
            reason: r,
            signed_by: None,
        });
    }

    match st.engine.execute(inv) {
        Ok(res) => {
            let receipt = serde_json::to_value(&res.receipt).unwrap_or(JsonValue::Null);
            (StatusCode::OK, Json(receipt)).into_response()
        }
        Err(e) => {
            let body = serde_json::json!({"ok": false, "error": e.to_string()});
            (StatusCode::BAD_REQUEST, Json(body)).into_response()
        }
    }
}

async fn v1_dispatch(
    State(st): State<AppState>,
    method: axum::http::Method,
    Path(tail): Path<String>,
    Json(input): Json<JsonValue>,
) -> Response {
    let full_path = format!("/v1/{}", tail);
    let method_s = method.to_string();

    // Find exact match from generated registry
    let mut command_id = None;
    for (m, p, id) in &st.api_map {
        if *m == method_s && *p == full_path {
            command_id = Some(id.clone());
            break;
        }
    }

    let Some(command_id) = command_id else {
        let body = serde_json::json!({"ok": false, "error": "unknown route"});
        return (StatusCode::NOT_FOUND, Json(body)).into_response();
    };

    let inv = logline_core::Invocation::new(command_id, input);
    match st.engine.execute(inv) {
        Ok(res) => {
            let receipt = serde_json::to_value(&res.receipt).unwrap_or(JsonValue::Null);
            (StatusCode::OK, Json(receipt)).into_response()
        }
        Err(e) => {
            let body = serde_json::json!({"ok": false, "error": e.to_string()});
            (StatusCode::BAD_REQUEST, Json(body)).into_response()
        }
    }
}

// ---------------- MCP (minimal) ----------------

#[derive(Debug, Deserialize)]
struct McpSseQuery {
    #[serde(default)]
    session_id: Option<String>,
}

async fn mcp_sse(State(st): State<AppState>, Query(q): Query<McpSseQuery>) -> impl IntoResponse {
    let session_id = q.session_id.unwrap_or_else(|| Uuid::new_v4().to_string());
    let (tx, rx) = broadcast::channel::<String>(64);

    {
        let mut sessions = st.sessions.lock().unwrap();
        sessions.insert(session_id.clone(), tx.clone());
    }

    // initial hello
    let _ = tx.send(
        serde_json::json!({
            "jsonrpc": "2.0",
            "method": "server/ready",
            "params": {"session_id": session_id}
        })
        .to_string(),
    );

    let stream = BroadcastStream::new(rx).filter_map(|msg| {
        match msg {
            Ok(data) => Some(Ok::<axum::response::sse::Event, Infallible>(
                axum::response::sse::Event::default()
                    .event("message")
                    .data(data),
            )),
            Err(_) => None,
        }
    });

    axum::response::sse::Sse::new(stream)
}

#[derive(Debug, Deserialize)]
struct McpMsgQuery {
    session_id: String,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct JsonRpcRequest {
    jsonrpc: String,
    id: JsonValue,
    method: String,
    #[serde(default)]
    params: JsonValue,
}

#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: &'static str,
    id: JsonValue,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<JsonValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<JsonValue>,
}

async fn mcp_message(
    State(st): State<AppState>,
    Query(q): Query<McpMsgQuery>,
    Json(req): Json<JsonRpcRequest>,
) -> Response {
    let sender = {
        let sessions = st.sessions.lock().unwrap();
        sessions.get(&q.session_id).cloned()
    };

    let Some(sender) = sender else {
        let body = serde_json::json!({"ok": false, "error": "unknown session"});
        return (StatusCode::NOT_FOUND, Json(body)).into_response();
    };

    let resp = handle_mcp(&st, req).await;
    let _ = sender.send(resp.to_string());

    (StatusCode::ACCEPTED, Json(serde_json::json!({"ok": true}))).into_response()
}

async fn handle_mcp(st: &AppState, req: JsonRpcRequest) -> serde_json::Value {
    let id = req.id.clone();
    let ok = |result: JsonValue| {
        serde_json::to_value(JsonRpcResponse {
            jsonrpc: "2.0",
            id: id.clone(),
            result: Some(result),
            error: None,
        })
        .unwrap()
    };
    let err = |msg: &str| {
        serde_json::to_value(JsonRpcResponse {
            jsonrpc: "2.0",
            id: id.clone(),
            result: None,
            error: Some(serde_json::json!({"code": -32000, "message": msg})),
        })
        .unwrap()
    };

    match req.method.as_str() {
        "initialize" => ok(serde_json::json!({
            "serverInfo": {"name": "logline", "version": "0.1.0"},
            "capabilities": {"tools": {"list": true, "call": true}}
        })),
        "tools/list" => {
            let tools: Vec<JsonValue> = st
                .engine
                .index
                .commands
                .iter()
                .map(|c| {
                    serde_json::json!({
                        "name": c.expose.mcp.tool,
                        "description": c.summary,
                        "inputSchema": c.input_schema,
                        "outputSchema": c.output_schema
                    })
                })
                .collect();
            ok(serde_json::json!({"tools": tools}))
        }
        "tools/call" => {
            let name = req
                .params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let args = req
                .params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({}));

            let mut command_id = None;
            for (tool, id) in &st.tool_map {
                if tool == name {
                    command_id = Some(id.clone());
                    break;
                }
            }
            let Some(command_id) = command_id else {
                return err("unknown tool");
            };

            let inv = logline_core::Invocation::new(command_id, args);
            match st.engine.execute(inv) {
                Ok(res) => ok(serde_json::json!({
                    "content": [{"type": "json", "json": res.output}],
                    "receipt": res.receipt
                })),
                Err(e) => err(&e.to_string()),
            }
        }
        _ => err("method not supported"),
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let root = std::env::current_dir()?;
    let engine = Engine::load_from_root(&root)?;
    let api_map = generated_api::api_map();
    let tool_map = generated_mcp::tool_map();

    let st = AppState {
        engine,
        api_map,
        tool_map,
        sessions: Arc::new(Mutex::new(HashMap::new())),
    };

    let app = Router::new()
        .route("/health", get(health))
        .route("/dispatch", post(dispatch))
        .route("/v1/*tail", post(v1_dispatch))
        .route("/mcp/sse", get(mcp_sse))
        .route("/mcp/message", post(mcp_message))
        .with_state(st);

    let addr: SocketAddr = "127.0.0.1:7070".parse().unwrap();
    tracing::info!("listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .context("bind")?;
    axum::serve(listener, app)
        .await
        .context("serve")?;

    Ok(())
}
