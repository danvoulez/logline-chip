use worker::{event, Context, Env, Request, Response, Result};

#[event(fetch)]
pub async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    // Minimal: a gateway/proxy worker. Configure LOGLINE_ORIGIN_URL.
    let origin = env
        .var("LOGLINE_ORIGIN_URL")
        .map(|v| v.to_string())
        .unwrap_or_else(|_| "".into());

    if req.path() == "/health" {
        return Response::from_json(&serde_json::json!({
            "ok": true,
            "kind": "gateway",
            "origin": origin
        }));
    }

    if origin.is_empty() {
        return Response::error("LOGLINE_ORIGIN_URL not set", 500);
    }

    let url = format!("{}{}", origin.trim_end_matches('/'), req.path());
    let mut new_req = Request::new(&url, req.method())?;
    // Copy headers
    for (k, v) in req.headers().entries() {
        new_req.headers_mut().set(&k, &v)?;
    }
    // Copy body (best-effort)
    if let Ok(bytes) = req.bytes().await {
        if !bytes.is_empty() {
            *new_req.body_mut() = Some(bytes.into());
        }
    }

    worker::Fetch::Request(new_req).send().await
}
