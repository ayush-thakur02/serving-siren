// SPDX-License-Identifier: MIT
//! Sequential HTTP load generator.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use serving_siren::model::ToyModel;
use serving_siren::server::{start, ServerConfig};

fn main() {
    let model = ToyModel::random(8, 4, 42).unwrap();
    let handle = start(
        ServerConfig {
            addr: "127.0.0.1:0".parse().unwrap(),
            max_batch: 8,
            max_wait: Duration::from_millis(5),
        },
        model,
    )
    .unwrap();
    let addr = handle.addr();
    let body = "{\"input\":[1,2,3,4,5,6,7,8]}";
    let request = format!(
        "POST /v1/predict HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{}",
        body.len(),
        body
    );
    let requests = 2_000usize;
    let mut latencies = Vec::with_capacity(requests);
    let total_start = Instant::now();
    for _ in 0..requests {
        let start = Instant::now();
        let mut stream = TcpStream::connect(addr).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200"));
        latencies.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let elapsed = total_start.elapsed().as_secs_f64();
    latencies.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p50 = latencies[latencies.len() / 2];
    let p95 = latencies[(latencies.len() * 95 / 100).min(latencies.len() - 1)];
    println!("requests,requests_per_second,p50_ms,p95_ms");
    println!(
        "{requests},{:.2},{p50:.4},{p95:.4}",
        requests as f64 / elapsed
    );
    handle.stop().unwrap();
}
