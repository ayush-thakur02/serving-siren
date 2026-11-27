// SPDX-License-Identifier: MIT
//! Minimal HTTP/1.1 request parsing and response writing.

use std::io::{BufRead, Read, Write};

use crate::{Error, Result};

#[derive(Clone, Debug)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

#[derive(Clone, Debug)]
pub struct Response {
    pub status: u16,
    pub reason: &'static str,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

impl Response {
    pub fn ok_json(body: String) -> Self {
        Self {
            status: 200,
            reason: "OK",
            content_type: "application/json",
            body: body.into_bytes(),
        }
    }

    pub fn ok_text(body: impl Into<String>) -> Self {
        Self {
            status: 200,
            reason: "OK",
            content_type: "text/plain; charset=utf-8",
            body: body.into().into_bytes(),
        }
    }

    pub fn bad_request(message: &str) -> Self {
        Self::ok_json(format!("{{\"error\":\"{}\"}}", escape(message))).with_status(400, "Bad Request")
    }

    pub fn not_found() -> Self {
        Self::ok_json("{\"error\":\"not found\"}".to_string()).with_status(404, "Not Found")
    }

    pub fn with_status(mut self, status: u16, reason: &'static str) -> Self {
        self.status = status;
        self.reason = reason;
        self
    }
}

fn escape(value: &str) -> String {
    value.replace('"', "\\\"")
}

pub fn read_request<R: BufRead>(reader: &mut R) -> Result<Request> {
    let mut line = String::new();
    if reader
        .read_line(&mut line)
        .map_err(|error| Error::Io(error.to_string()))?
        == 0
    {
        return Err(Error::Format("empty request".to_string()));
    }
    if line.len() > 8192 {
        return Err(Error::Format("request line too long".to_string()));
    }
    let mut parts = line.trim_end().split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| Error::Format("missing method".to_string()))?
        .to_string();
    let path = parts
        .next()
        .ok_or_else(|| Error::Format("missing path".to_string()))?
        .to_string();
    let version = parts
        .next()
        .ok_or_else(|| Error::Format("missing HTTP version".to_string()))?;
    if version != "HTTP/1.1" && version != "HTTP/1.0" {
        return Err(Error::Format("unsupported HTTP version".to_string()));
    }

    let mut headers = Vec::new();
    loop {
        let mut header = String::new();
        if reader
            .read_line(&mut header)
            .map_err(|error| Error::Io(error.to_string()))?
            == 0
        {
            return Err(Error::Format("truncated headers".to_string()));
        }
        if header == "\r\n" || header == "\n" {
            break;
        }
        if headers.len() >= 32 || header.len() > 8192 {
            return Err(Error::Format("headers too large".to_string()));
        }
        let (name, value) = header
            .split_once(':')
            .ok_or_else(|| Error::Format("invalid header".to_string()))?;
        headers.push((name.trim().to_string(), value.trim().to_string()));
    }

    let length = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .map(|(_, value)| value.parse::<usize>())
        .transpose()
        .map_err(|_| Error::Format("invalid content-length".to_string()))?
        .unwrap_or(0);
    if length > 64 * 1024 {
        return Err(Error::Format("request body too large".to_string()));
    }
    let mut body = vec![0u8; length];
    if length > 0 {
        reader
            .read_exact(&mut body)
            .map_err(|error| Error::Io(error.to_string()))?;
    }
    Ok(Request {
        method,
        path,
        headers,
        body,
    })
}

pub fn write_response<W: Write>(writer: &mut W, response: &Response) -> Result<()> {
    write!(
        writer,
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        response.status,
        response.reason,
        response.content_type,
        response.body.len()
    )
    .map_err(|error| Error::Io(error.to_string()))?;
    writer
        .write_all(&response.body)
        .map_err(|error| Error::Io(error.to_string()))?;
    writer.flush().map_err(|error| Error::Io(error.to_string()))
}
