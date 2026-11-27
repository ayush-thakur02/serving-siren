// SPDX-License-Identifier: MIT
//! CLI: model generation and server startup.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;

use serving_siren::model::ToyModel;
use serving_siren::server::{start, ServerConfig};
use serving_siren::Result;

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        print_usage();
        return Ok(());
    }
    let options = parse_options(&args[2..]);
    match args[1].as_str() {
        "gen-model" => generate_model(&options),
        "serve" => serve(&options),
        "help" | "--help" | "-h" => {
            print_usage();
            Ok(())
        }
        other => Err(serving_siren::Error::input(format!(
            "unknown command {other:?}; run with --help"
        ))),
    }
}

fn generate_model(options: &HashMap<String, String>) -> Result<()> {
    let path: &String = options
        .get("--out")
        .ok_or_else(|| serving_siren::Error::input("--out PATH is required"))?;
    let input_dim = usize_option(options, "--input-dim", 8)?;
    let output_dim = usize_option(options, "--output-dim", 4)?;
    let seed = u64_option(options, "--seed", 42)?;
    let model = ToyModel::random(input_dim, output_dim, seed)?;
    model.save(Path::new(path.as_str()))?;
    println!(
        "model={path} input_dim={input_dim} output_dim={output_dim}"
    );
    Ok(())
}

fn serve(options: &HashMap<String, String>) -> Result<()> {
    let model_path: &String = options
        .get("--model")
        .ok_or_else(|| serving_siren::Error::input("--model PATH is required"))?;
    let model = ToyModel::load(Path::new(model_path.as_str()))?;
    let addr_text = options
        .get("--addr")
        .cloned()
        .unwrap_or_else(|| "127.0.0.1:8080".to_string());
    let addr: SocketAddr = addr_text
        .parse()
        .map_err(|_| serving_siren::Error::input("--addr is not a socket address"))?;
    let config = ServerConfig {
        addr,
        max_batch: usize_option(options, "--max-batch", 8)?,
        max_wait: Duration::from_millis(u64_option(options, "--max-wait-ms", 5)?),
    };
    let handle = start(config, model)?;
    println!("listening={}", handle.addr());
    handle.wait()
}

fn parse_options(args: &[String]) -> HashMap<String, String> {
    let mut options = HashMap::new();
    let mut index = 0;
    while index < args.len() {
        if args[index].starts_with("--") && index + 1 < args.len() {
            options.insert(args[index].clone(), args[index + 1].clone());
            index += 2;
        } else {
            index += 1;
        }
    }
    options
}

fn usize_option(options: &HashMap<String, String>, name: &str, default: usize) -> Result<usize> {
    match options.get(name) {
        Some(value) => value
            .parse()
            .map_err(|_| serving_siren::Error::input(format!("{name} must be an integer"))),
        None => Ok(default),
    }
}

fn u64_option(options: &HashMap<String, String>, name: &str, default: u64) -> Result<u64> {
    match options.get(name) {
        Some(value) => value
            .parse()
            .map_err(|_| serving_siren::Error::input(format!("{name} must be an integer"))),
        None => Ok(default),
    }
}

fn print_usage() {
    println!(
        "\
serving-siren — dynamic-batching inference server

USAGE:
  serving-siren <command> [options]

COMMANDS:
  gen-model  Write a deterministic toy linear model
  serve      Start the HTTP server
  help       Show this message

OPTIONS:
  --out PATH          Model output for gen-model
  --model PATH        Model input for serve
  --input-dim N       Input dimension (default: 8)
  --output-dim N      Output dimension (default: 4)
  --addr ADDR         Listen address (default: 127.0.0.1:8080)
  --max-batch N       Maximum batch size (default: 8)
  --max-wait-ms N     Batch wait in milliseconds (default: 5)
  --seed N            Deterministic model seed

ENDPOINTS:
  GET  /healthz
  GET  /readyz
  GET  /metrics
  GET  /v1/info
  POST /v1/predict    body: {\"input\":[numbers]}
"
    );
}
