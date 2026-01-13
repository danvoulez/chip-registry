#![forbid(unsafe_code)]
use serde::{Serialize, Deserialize};
use serde_json::Value as Json;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chip {
    pub did: String,
    pub serial: u32,
    pub supply: u32,
    pub blueprint_cid: String,
    pub owner_did: String,
    pub jwk_pub: Json,
    pub revoked: bool,
    pub created_at: i64,
}
