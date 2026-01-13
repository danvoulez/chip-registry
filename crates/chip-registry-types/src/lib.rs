#![forbid(unsafe_code)]
use serde::{Serialize, Deserialize};
use serde_json::Value as Json;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Alias { pub namespace: String, pub name: String }

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MintRequest { pub blueprint: Json, pub supply: Option<u32>, pub alias: Option<Alias> }
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MintResponse { pub did: String, pub serial: u32, pub supply: u32, pub blueprint_cid: String, pub receipt: Json }

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TransferRequest { pub did: String, pub to_did: String }
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TransferResponse { pub did: String, pub to_did: String, pub receipt: Json }

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RevokeRequest { pub did: String, pub reason: Option<String> }
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RevokeResponse { pub did: String, pub receipt: Json }

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AliasRequest { pub namespace: String, pub name: String, pub did: String }
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AliasResponse { pub namespace: String, pub name: String, pub did: String, pub receipt: Json }
