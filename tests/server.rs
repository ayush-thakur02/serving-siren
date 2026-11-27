// SPDX-License-Identifier: MIT
//! End-to-end HTTP server tests.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use serving_siren::model::ToyModel;
use serving_siren::server::{start, ServerConfig};

fn request(addr: std::net::SocketAddr, payload: &str) -> String {
    let mut stream = TcpStream::connect(addr).unwrap();
    stream.write_all(payload.as_bytes()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

#[test]
fn serves_health_metrics_and_predictions() {
    let handle = start(
        ServerConfig {
            addr: "127.0.0.1:0".parse().unwrap(),
            max_batch: 4,
            max_wait: Duration::from_millis(10),
        },
        ToyModel::random(8, 4, 42).unwrap(),
    )
    .unwrap();
    let addr = handle.addr();

    let health = request(addr, "GET /healthz HTTP/1.1\r\nHost: localhost\r\n\r\n");
    assert!(health.starts_with("HTTP/1.1 200"));
    assert!(health.ends_with("ok\n"));

    let metrics = request(addr, "GET /metrics HTTP/1.1\r\nHost: localhost\r\n\r\n");
    assert!(metrics.contains("serving_siren_requests_total"));

    let body = "{\"input\":[1,2,3,4,5,6,7,8]}";
    let prediction = request(
        addr,
        &format!(
            "POST /v1/predict HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        ),
    );
    assert!(prediction.starts_with("HTTP/1.1 200"));
    assert!(prediction.contains("\"output\""));
    assert!(prediction.contains("serving-siren") == false);

    let missing = request(addr, "GET /missing HTTP/1.1\r\nHost: localhost\r\n\r\n");
    assert!(missing.starts_with("HTTP/1.1 404"));
    handle.stop().unwrap();
}

#[test]
fn rejects_bad_predictions() {
    let handle = start(
        ServerConfig {
            addr: "127.0.0.1:0".parse().unwrap(),
            max_batch: 2,
            max_wait: Duration::from_millis(5),
        },
        ToyModel::random(2, 1, 1).unwrap(),
    )
    .unwrap();
    let body = "{\"input\":[1]}";
    let response = request(
        handle.addr(),
        &format!(
            "POST /v1/predict HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        ),
    );
    assert!(response.starts_with("HTTP/1.1 400"));
    handle.stop().unwrap();
}
