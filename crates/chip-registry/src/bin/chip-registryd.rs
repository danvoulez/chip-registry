#![cfg(feature = "server")]
use axum::{routing::{post, get}, Router, extract::{Path, State}, http::StatusCode, response::IntoResponse};
use tower_http::cors::CorsLayer;
use serde_json::{json, Value as Json};
use std::{sync::{Arc, RwLock}, collections::HashMap, net::SocketAddr};
use ubl_axum_kit as kit;
use chip_registry_types::*;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64URL, Engine as _};
use ed25519_dalek::{SigningKey, Signer, pkcs8::DecodePrivateKey};

#[derive(Clone)]
struct Store {
    jwks_uri: String,
    signing_pem: Option<String>,
    chips: Arc<RwLock<HashMap<String, chip_registry::Chip>>>,
    history: Arc<RwLock<HashMap<String, Vec<Json>>>>,
    aliases: Arc<RwLock<HashMap<(String,String), String>>>,
}

fn did_from_pubkey(x_bytes: &[u8]) -> String { format!("did:key:z{}", B64URL.encode(x_bytes)) }
fn jwk_pub_from_bytes(x_bytes: &[u8]) -> Json { json!({"kty":"OKP","crv":"Ed25519","x": B64URL.encode(x_bytes) }) }

fn cid_of(value: &Json) -> String {
    let bytes = json_atomic_lite::canonical_bytes(value);
    let hash = blake3::hash(&bytes);
    format!("cid:blake3:{:x}", hash)
}

fn sign_receipt(store: &Store, receipt: &mut Json) {
    if let Some(pem) = &store.signing_pem {
        if let Ok(sk) = SigningKey::from_pkcs8_pem(pem) {
            let bytes = serde_json::to_vec(receipt).unwrap();
            let sig = sk.sign(&bytes);
            receipt["sig"] = json!({"alg":"EdDSA","kid":"#key-1","jws": B64URL.encode(sig.to_bytes())});
            receipt["who"]["key_id"] = Json::String("#key-1".into());
        }
    }
}

async fn mint(State(store): State<Store>, headers: axum::http::HeaderMap, axum::Json(req): axum::Json<MintRequest>) -> impl IntoResponse {
    let actor = kit::actor_from_headers(&headers, &store.jwks_uri);
    let actor_did = actor.as_ref().map(|a| a.did.as_str()).unwrap_or("anonymous");
    let supply = req.supply.unwrap_or(1);
    let blueprint_cid = cid_of(&req.blueprint);

    // generate random key for the chip instance
    let sk = ed25519_dalek::SigningKey::generate(&mut rand_core::OsRng);
    let vk = sk.verifying_key();
    let did = did_from_pubkey(&vk.to_bytes());
    let chip = chip_registry::Chip {
        did: did.clone(),
        serial: 1,
        supply,
        blueprint_cid: blueprint_cid.clone(),
        owner_did: actor_did.to_string(),
        jwk_pub: jwk_pub_from_bytes(&vk.to_bytes()),
        revoked: false,
        created_at: kit::now_ts(),
    };
    store.chips.write().unwrap().insert(did.clone(), chip.clone());

    let mut receipt = json!({
        "kind":"chip.mint.v1",
        "who":{"did": actor_did, "key_id": null},
        "trace":{"trace_id": kit::new_trace_id(), "jwt_jti": actor.as_ref().and_then(|v| v.jti.clone()), "ts": kit::now_ts() },
        "body":{"did": did, "serial": 1, "supply": supply, "blueprint_cid": blueprint_cid }
    });
    sign_receipt(&store, &mut receipt);
    store.history.write().unwrap().entry(chip.did.clone()).or_default().push(receipt.clone());

    let resp = MintResponse {
        did: chip.did, serial: 1, supply, blueprint_cid, receipt
    };
    kit::json_response(StatusCode::OK, &resp)
}

async fn get_chip(State(store): State<Store>, Path(did): Path<String>) -> impl IntoResponse {
    if let Some(chip) = store.chips.read().unwrap().get(&did).cloned() {
        let hist = store.history.read().unwrap().get(&did).cloned().unwrap_or_default();
        return kit::json_response(StatusCode::OK, &json!({"chip": chip, "history": hist}));
    }
    kit::json_response(StatusCode::NOT_FOUND, &json!({"error":"not found"}))
}

async fn transfer(State(store): State<Store>, headers: axum::http::HeaderMap, axum::Json(req): axum::Json<TransferRequest>) -> impl IntoResponse {
    let actor = kit::actor_from_headers(&headers, &store.jwks_uri);
    let actor_did = actor.as_ref().map(|a| a.did.as_str()).unwrap_or("anonymous");
    if let Some(chip) = store.chips.write().unwrap().get_mut(&req.did) {
        let from = chip.owner_did.clone();
        chip.owner_did = req.to_did.clone();
        let mut receipt = json!({
            "kind":"chip.transfer.v1",
            "who":{"did": actor_did, "key_id": null},
            "trace":{"trace_id": kit::new_trace_id(), "jwt_jti": actor.as_ref().and_then(|v| v.jti.clone()), "ts": kit::now_ts() },
            "body":{"did": chip.did, "from": from, "to": chip.owner_did }
        });
        sign_receipt(&store, &mut receipt);
        store.history.write().unwrap().entry(chip.did.clone()).or_default().push(receipt.clone());
        let resp = TransferResponse { did: chip.did.clone(), to_did: chip.owner_did.clone(), receipt };
        return kit::json_response(StatusCode::OK, &resp);
    }
    kit::json_response(StatusCode::NOT_FOUND, &json!({"error":"not found"}))
}

async fn revoke(State(store): State<Store>, headers: axum::http::HeaderMap, axum::Json(req): axum::Json<RevokeRequest>) -> impl IntoResponse {
    let actor = kit::actor_from_headers(&headers, &store.jwks_uri);
    let actor_did = actor.as_ref().map(|a| a.did.as_str()).unwrap_or("anonymous");
    if let Some(chip) = store.chips.write().unwrap().get_mut(&req.did) {
        chip.revoked = true;
        let mut receipt = json!({
            "kind":"chip.revoke.v1",
            "who":{"did": actor_did, "key_id": null},
            "trace":{"trace_id": kit::new_trace_id(), "jwt_jti": actor.as_ref().and_then(|v| v.jti.clone()), "ts": kit::now_ts() },
            "body":{"did": chip.did, "reason": req.reason }
        });
        sign_receipt(&store, &mut receipt);
        store.history.write().unwrap().entry(chip.did.clone()).or_default().push(receipt.clone());
        let resp = RevokeResponse { did: chip.did.clone(), receipt };
        return kit::json_response(StatusCode::OK, &resp);
    }
    kit::json_response(StatusCode::NOT_FOUND, &json!({"error":"not found"}))
}

async fn alias(State(store): State<Store>, headers: axum::http::HeaderMap, axum::Json(req): axum::Json<AliasRequest>) -> impl IntoResponse {
    let actor = kit::actor_from_headers(&headers, &store.jwks_uri);
    let actor_did = actor.as_ref().map(|a| a.did.as_str()).unwrap_or("anonymous");
    store.aliases.write().unwrap().insert((req.namespace.clone(), req.name.clone()), req.did.clone());
    let mut receipt = json!({
        "kind":"chip.alias.v1",
        "who":{"did": actor_did, "key_id": null},
        "trace":{"trace_id": kit::new_trace_id(), "jwt_jti": actor.as_ref().and_then(|v| v.jti.clone()), "ts": kit::now_ts() },
        "body":{"namespace": req.namespace, "name": req.name, "did": req.did }
    });
    sign_receipt(&store, &mut receipt);
    store.history.write().unwrap().entry(receipt["body"]["did"].as_str().unwrap().to_string()).or_default().push(receipt.clone());
    kit::json_response(StatusCode::OK, &receipt)
}

async fn resolve_alias(State(store): State<Store>, Path((ns, name)): Path<(String,String)>) -> impl IntoResponse {
    if let Some(did) = store.aliases.read().unwrap().get(&(ns.clone(), name.clone())).cloned() {
        kit::json_response(StatusCode::OK, &json!({"did": did}))
    } else {
        kit::json_response(StatusCode::NOT_FOUND, &json!({"error":"not found"}))
    }
}

async fn openapi() -> impl IntoResponse {
    let doc = serde_json::json!({
        "openapi":"3.0.0",
        "info":{"title":"Chip Registry API","version":"1"},
        "paths":{
            "/v1/chips/mint":{"post":{}},
            "/v1/chips/{did}":{"get":{}},
            "/v1/chips/transfer":{"post":{}},
            "/v1/chips/revoke":{"post":{}},
            "/v1/alias":{"post":{}},
            "/v1/alias/{ns}/{name}":{"get":{}}
        }
    });
    kit::json_response(StatusCode::OK, &doc)
}

async fn well_known() -> impl IntoResponse {
    kit::json_response(StatusCode::OK, &json!({"version":"1","base":"http://localhost:8989","openapi":"http://localhost:8989/v1/openapi.json"}))
}

#[tokio::main]
async fn main() {
    let state = Store {
        jwks_uri: std::env::var("JWKS_URI").unwrap_or("https://id.ubl.agency/.well-known/jwks.json".into()),
        signing_pem: std::env::var("REGISTRY_SIGNING_PEM").ok(),
        chips: Arc::new(RwLock::new(HashMap::new())),
        history: Arc::new(RwLock::new(HashMap::new())),
        aliases: Arc::new(RwLock::new(HashMap::new())),
    };
    let app = Router::new()
        .route("/.well-known/ubl-registry", get(well_known))
        .route("/v1/openapi.json", get(openapi))
        .route("/v1/chips/mint", post(mint))
        .route("/v1/chips/:did", get(get_chip))
        .route("/v1/chips/transfer", post(transfer))
        .route("/v1/chips/revoke", post(revoke))
        .route("/v1/alias", post(alias))
        .route("/v1/alias/:ns/:name", get(resolve_alias))
        .with_state(state.clone())
        .layer(CorsLayer::very_permissive());
    let addr: SocketAddr = ([0,0,0,0], 8989).into();
    println!("chip-registryd on http://{}", addr);
    axum::Server::bind(&addr).serve(app.into_make_service()).await.unwrap();
}
