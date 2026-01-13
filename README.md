# UBL Registry Workspace (v1)

Axum-based services with a **single UBL ID (DID)** across apps:
- `id.ubl.agency` (external): your existing **ubl-auth** (OIDC/JWKS)
- `dir.ubl.agency`: **Directory** (subjects, aliases, links, resolve)
- `chip.ubl.agency`: **Chip Registry** (mint/transfer/revoke/alias)
- Shared crate: `ubl-axum-kit` (auth verify, helpers, JSON✯Atomic bytes)

This repo ships in-memory servers plus SQLite schemas & OpenAPI stubs.

## Quickstart
```bash
# build everything
cargo build --release

# run Directory
(cd crates/ubl-directory && cargo run --bin directoryd)

# run Chip Registry
(cd crates/chip-registry && cargo run --bin chip-registryd)

# ENV (both services)
export JWKS_URI="https://id.ubl.agency/.well-known/jwks.json"
export REGISTRY_SIGNING_PEM="$(cat ed25519-private.pk8.pem)"   # optional (sign receipts)
```

## Smoke
```bash
# Register a subject (Directory)
curl -s -X POST localhost:8990/v1/subjects -H 'content-type: application/json' \
  -H "authorization: Bearer $UBL_TOKEN" \
  -d '{"did":"did:key:zDemo","kind":"client","display_name":"Demo App"}' | jq .

# Mint a chip (Chip Registry)
curl -s -X POST localhost:8989/v1/chips/mint -H 'content-type: application/json' \
  -H "authorization: Bearer $UBL_TOKEN" \
  -d '{"blueprint":{"type":"dataset-pass","tier":"alpha"},"supply":1}' | jq .
```
