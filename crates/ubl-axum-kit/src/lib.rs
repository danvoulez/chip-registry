#![forbid(unsafe_code)]
use axum::{http::HeaderMap, response::IntoResponse};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64URL, Engine as _};
use ed25519_dalek::{VerifyingKey, Signature, Verifier};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use time::OffsetDateTime;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectCtx {
    pub did: String,
    pub iss: String,
    pub jti: Option<String>,
    pub scope: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiError { pub error: String, pub code: String, pub trace_id: String }
impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        let body = serde_json::to_string(&self).unwrap_or_else(|_| "{\"error\":\"internal\"}".to_string());
        (axum::http::StatusCode::BAD_REQUEST, [("content-type","application/json")], body).into_response()
    }
}

#[derive(Debug, Deserialize)]
struct Jwk { kty:String, crv:Option<String>, x:Option<String>, kid:Option<String> }
#[derive(Debug, Deserialize)]
struct Jwks { keys: Vec<Jwk> }

fn fetch_jwks(uri: &str) -> Result<Jwks, String> {
    let resp = ureq::get(uri).call().map_err(|e| format!("jwks http: {e}"))?;
    let body = resp.into_string().map_err(|e| format!("jwks body: {e}"))?;
    serde_json::from_str(&body).map_err(|e| format!("jwks json: {e}"))
}
fn key_by_kid(jwks: &Jwks, kid: &str) -> Option<VerifyingKey> {
    for k in &jwks.keys {
        if k.kty != "OKP" { continue; }
        if k.crv.as_deref() != Some("Ed25519") { continue; }
        let k_kid = k.kid.as_deref().unwrap_or_default();
        if k_kid == kid || k_kid.is_empty() {
            if let Some(x) = &k.x {
                if let Ok(bytes) = B64URL.decode(x.as_bytes()) {
                    if let Ok(vk) = VerifyingKey::from_bytes(bytes[..].try_into().ok()?) {
                        return Some(vk);
                    }
                }
            }
        }
    }
    None
}

pub fn verify_bearer_jwt(authz_header: &str, jwks_uri: &str) -> Result<SubjectCtx, String> {
    if !authz_header.starts_with("Bearer ") { return Err("missing bearer".into()); }
    let token = &authz_header[7..];
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 { return Err("bad jwt".into()); }

    let header_json = String::from_utf8(B64URL.decode(parts[0].as_bytes()).map_err(|_| "b64")?).map_err(|_| "utf8")?;
    let payload_json = String::from_utf8(B64URL.decode(parts[1].as_bytes()).map_err(|_| "b64")?).map_err(|_| "utf8")?;
    let header: Json = serde_json::from_str(&header_json).map_err(|_| "json")?;
    let payload: Json = serde_json::from_str(&payload_json).map_err(|_| "json")?;
    let kid = header.get("kid").and_then(|v| v.as_str()).ok_or("kid")?;

    let jwks = fetch_jwks(jwks_uri)?;
    let vk = key_by_kid(&jwks, kid).ok_or("no key")?;

    let msg = format!("{}.{}", parts[0], parts[1]);
    let sig_bytes = B64URL.decode(parts[2].as_bytes()).map_err(|_| "b64")?;
    let sig = Signature::from_bytes(sig_bytes[..].try_into().map_err(|_| "sig")?);
    vk.verify_strict(msg.as_bytes(), &sig).map_err(|_| "sig verify")?;

    let did = payload.get("sub").and_then(|v| v.as_str()).ok_or("sub")?.to_string();
    let iss = payload.get("iss").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let jti = payload.get("jti").and_then(|v| v.as_str()).map(|s| s.to_string());
    let scope = payload.get("scope").and_then(|v| v.as_str()).unwrap_or("").split_whitespace().map(|s| s.to_string()).collect();
    Ok(SubjectCtx{ did, iss, jti, scope })
}

pub fn actor_from_headers(headers: &HeaderMap, jwks_uri: &str) -> Option<SubjectCtx> {
    headers.get("authorization").and_then(|v| v.to_str().ok()).and_then(|h| verify_bearer_jwt(h, jwks_uri).ok())
}

pub fn json_response<T: serde::Serialize>(status: axum::http::StatusCode, body: &T) -> impl IntoResponse {
    let s = serde_json::to_string_pretty(body).unwrap_or_else(|_| "{}".to_string());
    (status, [("content-type","application/json")], s)
}

pub fn now_ts() -> i64 { OffsetDateTime::now_utc().unix_timestamp() }

pub fn new_trace_id() -> String { ulid::Ulid::new().to_string() }
