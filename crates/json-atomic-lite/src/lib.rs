#![forbid(unsafe_code)]
use serde_json::{Value as Json, Map};

pub fn canonicalize(v: &Json) -> Json {
    match v {
        Json::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let mut new = Map::new();
            for k in keys {
                new.insert(k.clone(), canonicalize(&map[k]));
            }
            Json::Object(new)
        }
        Json::Array(arr) => Json::Array(arr.iter().map(canonicalize).collect()),
        _ => v.clone(),
    }
}
pub fn canonical_bytes(v: &Json) -> Vec<u8> {
    serde_json::to_vec(&canonicalize(v)).expect("json")
}
