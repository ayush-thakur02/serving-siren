// SPDX-License-Identifier: MIT
//! HTTP parser and response tests.

use std::io::Cursor;

use serving_siren::http::{read_request, write_response, Response};

#[test]
fn parses_request_with_body() {
    let raw = b"POST /v1/predict HTTP/1.1\r\nHost: localhost\r\nContent-Length: 5\r\n\r\nhello";
    let mut reader = Cursor::new(raw);
    let request = read_request(&mut reader).unwrap();
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/v1/predict");
    assert_eq!(request.body, b"hello");
    assert_eq!(request.header("host"), Some("localhost"));
}

#[test]
fn rejects_malformed_requests() {
    let mut reader = Cursor::new(b"GET /healthz\r\n\r\n");
    assert!(read_request(&mut reader).is_err());
    let mut reader = Cursor::new(b"GET / HTTP/1.1\r\nBadHeader\r\n\r\n");
    assert!(read_request(&mut reader).is_err());
}

#[test]
fn writes_response() {
    let mut output = Vec::new();
    write_response(&mut output, &Response::ok_text("ok\n")).unwrap();
    let text = String::from_utf8(output).unwrap();
    assert!(text.starts_with("HTTP/1.1 200 OK"));
    assert!(text.contains("Content-Length: 3"));
    assert!(text.ends_with("ok\n"));
}
