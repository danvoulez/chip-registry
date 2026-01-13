#![forbid(unsafe_code)]
use serde_json::json;
use chip_registry_types::*;

#[derive(Debug, Clone)]
pub struct Client { base: String, token: Option<String> }

impl Client {
    pub fn new<S: Into<String>>(base: S) -> Self { Self { base: base.into(), token: None } }
    pub fn with_token<S: Into<String>>(mut self, token: S) -> Self { self.token = Some(token.into()); self }

    fn post(&self, path: &str) -> ureq::Request {
        let url = format!("{}{}", self.base, path);
        let mut r = ureq::post(&url).set("content-type","application/json");
        if let Some(t) = &self.token {
            r = r.set("authorization", &format!("Bearer {}", t));
        }
        r
    }

    pub fn mint(&self, body: &MintRequest) -> Result<MintResponse, String> {
        self.post("/v1/chips/mint").send_json(body).map_err(|e| format!("req: {e}"))
            .and_then(|resp| resp.into_json().map_err(|e| format!("json: {e}")))
    }
    pub fn transfer(&self, body: &TransferRequest) -> Result<TransferResponse, String> {
        self.post("/v1/chips/transfer").send_json(body).map_err(|e| format!("req: {e}"))
            .and_then(|resp| resp.into_json().map_err(|e| format!("json: {e}")))
    }
    pub fn revoke(&self, body: &RevokeRequest) -> Result<RevokeResponse, String> {
        self.post("/v1/chips/revoke").send_json(body).map_err(|e| format!("req: {e}"))
            .and_then(|resp| resp.into_json().map_err(|e| format!("json: {e}")))
    }
    pub fn alias(&self, body: &AliasRequest) -> Result<AliasResponse, String> {
        self.post("/v1/alias").send_json(body).map_err(|e| format!("req: {e}"))
            .and_then(|resp| resp.into_json().map_err(|e| format!("json: {e}")))
    }
}
