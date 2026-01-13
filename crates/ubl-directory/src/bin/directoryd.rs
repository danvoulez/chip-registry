use axum::{routing::{post, get}, Router, extract::{State, Path, Query}, http::StatusCode, response::IntoResponse};
use tower_http::cors::CorsLayer;
use serde::{Serialize, Deserialize};
use serde_json::{json, Value as Json};
use std::{collections::HashMap, sync::{Arc, RwLock}, net::SocketAddr};
use ubl_axum_kit as kit;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Subject {
    did: String,
    kind: String,
    display_name: Option<String>,
    jwks: Option<Json>,
    claims: Option<Json>,
    metadata: Option<Json>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SubjectRecord { subject: Subject, cid: String, created_at: i64, updated_at: i64 }

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Alias { namespace: String, name: String, did: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Link { from_did: String, rel: String, to_did: String, data: Option<Json> }

#[derive(Clone)]
struct Store {
    jwks_uri: String,
    subjects: Arc<RwLock<HashMap<String, SubjectRecord>>>,
    aliases: Arc<RwLock<HashMap<(String,String), String>>>,
    alias_history: Arc<RwLock<Vec<Json>>>,
    links: Arc<RwLock<Vec<Json>>>,
    objects: Arc<RwLock<HashMap<String, Json>>>,
}

fn cid(v: &Json) -> String {
    let bytes = json_atomic_lite::canonical_bytes(v);
    let hash = blake3::hash(&bytes);
    format!("cid:blake3:{:x}", hash)
}

async fn create_subject(State(store): State<Store>, headers: axum::http::HeaderMap, axum::Json(subj): axum::Json<Subject>) -> impl IntoResponse {
    let actor = kit::actor_from_headers(&headers, &store.jwks_uri);
    let _actor_did = actor.as_ref().map(|a| a.did.as_str()).unwrap_or("anonymous");

    let obj = serde_json::to_value(&subj).unwrap();
    let subject_cid = cid(&obj);
    let now = kit::now_ts();
    let rec = SubjectRecord { subject: subj.clone(), cid: subject_cid.clone(), created_at: now, updated_at: now };
    store.subjects.write().unwrap().insert(subj.did.clone(), rec.clone());
    store.objects.write().unwrap().insert(subject_cid.clone(), obj.clone());

    let mut receipt = json!({
        "kind":"subject.register.v1",
        "who":{"did": _actor_did, "key_id": null},
        "trace":{"trace_id": kit::new_trace_id(), "jwt_jti": actor.as_ref().and_then(|v| v.jti.clone()), "ts": kit::now_ts() },
        "body":{ "did": subj.did, "cid": subject_cid }
    });
    kit::json_response(StatusCode::OK, &json!({ "subject": rec, "receipt": receipt }))
}

async fn get_subject(State(store): State<Store>, Path(did): Path<String>) -> impl IntoResponse {
    if let Some(rec) = store.subjects.read().unwrap().get(&did).cloned() {
        let proof = json!({"cid": rec.cid});
        return kit::json_response(StatusCode::OK, &json!({"subject": rec, "proof": proof}));
    }
    kit::json_response(StatusCode::NOT_FOUND, &json!({"error":"not found"}))
}

async fn create_alias(State(store): State<Store>, headers: axum::http::HeaderMap, axum::Json(alias): axum::Json<Alias>) -> impl IntoResponse {
    let actor = kit::actor_from_headers(&headers, &store.jwks_uri);
    let actor_did = actor.as_ref().map(|a| a.did.as_str()).unwrap_or("anonymous");

    store.aliases.write().unwrap().insert((alias.namespace.clone(), alias.name.clone()), alias.did.clone());
    let mut receipt = json!({
        "kind":"alias.v1",
        "who":{"did": actor_did, "key_id": null},
        "trace":{"trace_id": kit::new_trace_id(), "jwt_jti": actor.as_ref().and_then(|v| v.jti.clone()), "ts": kit::now_ts() },
        "body":{ "namespace": alias.namespace, "name": alias.name, "did": alias.did }
    });
    store.alias_history.write().unwrap().push(receipt.clone());
    kit::json_response(StatusCode::OK, &json!({"receipt": receipt}))
}

async fn get_alias(State(store): State<Store>, Path((ns, name)): Path<(String, String)>) -> impl IntoResponse {
    if let Some(did) = store.aliases.read().unwrap().get(&(ns.clone(), name.clone())).cloned() {
        kit::json_response(StatusCode::OK, &json!({"did": did}))
    } else {
        kit::json_response(StatusCode::NOT_FOUND, &json!({"error":"not found"}))
    }
}

#[derive(Deserialize)]
struct LinkQuery { from: Option<String>, rel: Option<String> }

async fn create_link(State(store): State<Store>, headers: axum::http::HeaderMap, axum::Json(link): axum::Json<Link>) -> impl IntoResponse {
    let actor = kit::actor_from_headers(&headers, &store.jwks_uri);
    let actor_did = actor.as_ref().map(|a| a.did.as_str()).unwrap_or("anonymous");
    let link_obj = serde_json::to_value(&link).unwrap();
    let link_cid = cid(&link_obj);
    let mut receipt = json!({
        "kind":"link.v1",
        "who":{"did": actor_did, "key_id": null},
        "trace":{"trace_id": kit::new_trace_id(), "jwt_jti": actor.as_ref().and_then(|v| v.jti.clone()), "ts": kit::now_ts() },
        "body":{ "cid": link_cid, "from_did": link.from_did, "rel": link.rel, "to_did": link.to_did }
    });
    store.links.write().unwrap().push(receipt.clone());
    kit::json_response(StatusCode::OK, &json!({"receipt": receipt}))
}

async fn list_links(State(store): State<Store>, Query(q): Query<LinkQuery>) -> impl IntoResponse {
    let items = store.links.read().unwrap().clone();
    // simple filter in response; in real impl you'd index
    kit::json_response(StatusCode::OK, &json!({"items": items}))
}

async fn resolve(State(store): State<Store>, Path(cid): Path<String>) -> impl IntoResponse {
    if let Some(obj) = store.objects.read().unwrap().get(&cid).cloned() {
        return kit::json_response(StatusCode::OK, &json!({"object": obj}));
    }
    kit::json_response(StatusCode::NOT_FOUND, &json!({"error":"not found"}))
}

async fn openapi() -> impl IntoResponse {
    let doc = serde_json::json!({
        "openapi":"3.0.0",
        "info":{"title":"UBL Directory API","version":"1"},
        "paths":{
            "/v1/subjects":{"post":{}},
            "/v1/subjects/{did}":{"get":{}},
            "/v1/aliases":{"post":{}},
            "/v1/aliases/{ns}/{name}":{"get":{}},
            "/v1/links":{"post":{}, "get":{}},
            "/v1/resolve/{cid}":{"get":{}}
        }
    });
    kit::json_response(StatusCode::OK, &doc)
}

async fn well_known() -> impl IntoResponse {
    kit::json_response(StatusCode::OK, &json!({"version":"1","base":"http://localhost:8990","openapi":"http://localhost:8990/v1/openapi.json"}))
}

#[tokio::main]
async fn main() {
    let state = Store {
        jwks_uri: std::env::var("JWKS_URI").unwrap_or("https://id.ubl.agency/.well-known/jwks.json".into()),
        subjects: Arc::new(RwLock::new(HashMap::new())),
        aliases: Arc::new(RwLock::new(HashMap::new())),
        alias_history: Arc::new(RwLock::new(Vec::new())),
        links: Arc::new(RwLock::new(Vec::new())),
        objects: Arc::new(RwLock::new(HashMap::new())),
    };
    let app = Router::new()
        .route("/.well-known/ubl-directory", get(well_known))
        .route("/v1/openapi.json", get(openapi))
        .route("/v1/subjects", post(create_subject))
        .route("/v1/subjects/:did", get(get_subject))
        .route("/v1/aliases", post(create_alias))
        .route("/v1/aliases/:ns/:name", get(get_alias))
        .route("/v1/links", post(create_link).get(list_links))
        .route("/v1/resolve/:cid", get(resolve))
        .with_state(state.clone())
        .layer(CorsLayer::very_permissive());
    let addr: SocketAddr = ([0,0,0,0], 8990).into();
    println!("directoryd on http://{}", addr);
    axum::Server::bind(&addr).serve(app.into_make_service()).await.unwrap();
}
