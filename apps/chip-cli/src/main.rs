use clap::{Parser, Subcommand};
use serde_json::Value as Json;
use std::{fs, io::{self, Read}};

#[derive(Parser)]
#[command(name = "chip")]
#[command(about = "Chips as text: CID + run + mint (UBL Registry)")]
struct Cli {
    #[command(subcommand)]
    command: Commands
}
#[derive(Subcommand)]
enum Commands {
    /// Compute CID (BLAKE3 of JSON-Atomic-like canonical bytes)
    Cid { path: String },
    /// Run chip with toy interpreter (stdin -> stdout)
    Run { path: String },
    /// Mint chip to registry using typed client
    Mint {
        path: String,
        #[arg(long)] registry: Option<String>,
        #[arg(long, default_value_t = 1)] supply: u32,
        #[arg(long)] alias: Option<String>,
    },
}

fn cid_blake3(bytes: &[u8]) -> String {
    let hash = blake3::hash(bytes);
    format!("cid:blake3:{:x}", hash)
}

fn run_chip(yaml: &str, input: &str) -> anyhow::Result<String> {
    #[derive(Debug, serde::Deserialize)]
    struct ChipOp { op: String, #[serde(default)] params: Json }
    #[derive(Debug, serde::Deserialize)]
    struct ChipWiring { #[serde(default)] serial: Vec<ChipOp> }
    #[derive(Debug, serde::Deserialize)]
    struct Chip { version: String, #[serde(default)] meta: Json, wiring: ChipWiring }

    let chip: Chip = serde_yaml::from_str(yaml)?;
    let mut out = input.to_string();
    for op in &chip.wiring.serial {
        match op.op.as_str() {
            "uppercase" => out = out.to_uppercase(),
            "suffix" => {
                let s = op.params.get("value").and_then(|v| v.as_str()).unwrap_or("");
                out.push_str(s);
            }
            _ => {}
        }
    }
    Ok(out)
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Cid { path } => {
            let yaml = fs::read_to_string(path)?;
            let json: Json = serde_yaml::from_str(&yaml)?;
            let bytes = json_atomic_lite::canonical_bytes(&json);
            println!("{}", cid_blake3(&bytes));
        }
        Commands::Run { path } => {
            let yaml = fs::read_to_string(path)?;
            let mut buf = String::new();
            io::stdin().read_to_string(&mut buf)?;
            println!("{}", run_chip(&yaml, buf.trim_end())?);
        }
        Commands::Mint { path, registry, supply, alias } => {
            let yaml = fs::read_to_string(path)?;
            let json: Json = serde_yaml::from_str(&yaml)?;
            let canon = json_atomic_lite::canonicalize(&json);
            let bytes = serde_json::to_vec(&canon)?;
            let cid = cid_blake3(&bytes);

            let base = registry
                .or_else(|| std::env::var("CHIP_REGISTRY_URL").ok())
                .unwrap_or_else(|| "http://localhost:8989".to_string());
            let tok = std::env::var("UBL_TOKEN").ok();
            let client = {
                let c = chip_registry_client::Client::new(base);
                if let Some(t) = tok { c.with_token(t) } else { c }
            };
            let alias_obj = alias.as_ref().and_then(|s| {
                let s2 = s.replace("/", ":");
                let mut it = s2.splitn(2, ":");
                let ns = it.next()?; let name = it.next()?;
                Some(chip_registry_types::Alias{ namespace: ns.to_string(), name: name.to_string() })
            });
            let req = chip_registry_types::MintRequest { blueprint: canon, supply: Some(supply), alias: alias_obj };
            let resp = client.mint(&req).map_err(|e| anyhow::anyhow!(e))?;
            println!("{}", serde_json::to_string_pretty(&serde_json::json!({
                "cid": cid,
                "mint_response": resp
            }))?);
        }
    }
    Ok(())
}
