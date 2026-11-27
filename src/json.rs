// SPDX-License-Identifier: MIT
//! Minimal JSON parser and serializer for request/response bodies.

use std::fmt::Write as _;

use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        match self {
            Self::Object(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            Self::Array(values) => Some(values),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            _ => None,
        }
    }

    pub fn parse(text: &str) -> Result<Self> {
        let mut parser = Parser {
            bytes: text.as_bytes(),
            position: 0,
        };
        let value = parser.value()?;
        parser.skip_whitespace();
        if parser.position != parser.bytes.len() {
            return Err(Error::Format("trailing JSON data".to_string()));
        }
        Ok(value)
    }

    pub fn render(&self) -> String {
        let mut output = String::new();
        self.render_into(&mut output);
        output
    }

    fn render_into(&self, output: &mut String) {
        match self {
            Self::Null => output.push_str("null"),
            Self::Bool(value) => output.push_str(if *value { "true" } else { "false" }),
            Self::Number(value) => {
                let _ = write!(output, "{value}");
            }
            Self::String(value) => render_string(value, output),
            Self::Array(values) => {
                output.push('[');
                for (index, value) in values.iter().enumerate() {
                    if index > 0 {
                        output.push(',');
                    }
                    value.render_into(output);
                }
                output.push(']');
            }
            Self::Object(entries) => {
                output.push('{');
                for (index, (key, value)) in entries.iter().enumerate() {
                    if index > 0 {
                        output.push(',');
                    }
                    render_string(key, output);
                    output.push(':');
                    value.render_into(output);
                }
                output.push('}');
            }
        }
    }
}

fn render_string(value: &str, output: &mut String) {
    output.push('"');
    for character in value.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(output, "\\u{:04x}", c as u32);
            }
            c => output.push(c),
        }
    }
    output.push('"');
}

struct Parser<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl<'a> Parser<'a> {
    fn skip_whitespace(&mut self) {
        while self.position < self.bytes.len()
            && matches!(self.bytes[self.position], b' ' | b'\n' | b'\r' | b'\t')
        {
            self.position += 1;
        }
    }

    fn value(&mut self) -> Result<JsonValue> {
        self.skip_whitespace();
        let byte = *self
            .bytes
            .get(self.position)
            .ok_or_else(|| Error::Format("unexpected end of JSON".to_string()))?;
        match byte {
            b'n' => self.keyword("null", JsonValue::Null),
            b't' => self.keyword("true", JsonValue::Bool(true)),
            b'f' => self.keyword("false", JsonValue::Bool(false)),
            b'"' => Ok(JsonValue::String(self.string()?)),
            b'[' => self.array(),
            b'{' => self.object(),
            b'-' | b'0'..=b'9' => self.number(),
            _ => Err(Error::Format("unexpected JSON token".to_string())),
        }
    }

    fn keyword(&mut self, word: &str, value: JsonValue) -> Result<JsonValue> {
        if self.bytes[self.position..].starts_with(word.as_bytes()) {
            self.position += word.len();
            Ok(value)
        } else {
            Err(Error::Format("invalid JSON keyword".to_string()))
        }
    }

    fn string(&mut self) -> Result<String> {
        if self.bytes.get(self.position) != Some(&b'"') {
            return Err(Error::Format("expected a JSON string".to_string()));
        }
        self.position += 1;
        let mut output = String::new();
        while self.position < self.bytes.len() {
            let byte = self.bytes[self.position];
            self.position += 1;
            match byte {
                b'"' => return Ok(output),
                b'\\' => {
                    let escape = *self
                        .bytes
                        .get(self.position)
                        .ok_or_else(|| Error::Format("truncated JSON escape".to_string()))?;
                    self.position += 1;
                    match escape {
                        b'"' => output.push('"'),
                        b'\\' => output.push('\\'),
                        b'/' => output.push('/'),
                        b'b' => output.push('\u{0008}'),
                        b'f' => output.push('\u{000c}'),
                        b'n' => output.push('\n'),
                        b'r' => output.push('\r'),
                        b't' => output.push('\t'),
                        _ => return Err(Error::Format("unsupported JSON escape".to_string())),
                    }
                }
                other => output.push(other as char),
            }
        }
        Err(Error::Format("unterminated JSON string".to_string()))
    }

    fn number(&mut self) -> Result<JsonValue> {
        let start = self.position;
        if self.bytes[self.position] == b'-' {
            self.position += 1;
        }
        while self.position < self.bytes.len()
            && matches!(self.bytes[self.position], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')
        {
            self.position += 1;
        }
        let text = std::str::from_utf8(&self.bytes[start..self.position])
            .map_err(|_| Error::Format("invalid number".to_string()))?;
        let value: f64 = text
            .parse()
            .map_err(|_| Error::Format("invalid JSON number".to_string()))?;
        if !value.is_finite() {
            return Err(Error::Format("JSON number is not finite".to_string()));
        }
        Ok(JsonValue::Number(value))
    }

    fn array(&mut self) -> Result<JsonValue> {
        self.position += 1;
        let mut values = Vec::new();
        self.skip_whitespace();
        if self.bytes.get(self.position) == Some(&b']') {
            self.position += 1;
            return Ok(JsonValue::Array(values));
        }
        loop {
            values.push(self.value()?);
            self.skip_whitespace();
            match self.bytes.get(self.position) {
                Some(b',') => self.position += 1,
                Some(b']') => {
                    self.position += 1;
                    return Ok(JsonValue::Array(values));
                }
                _ => return Err(Error::Format("invalid JSON array".to_string())),
            }
        }
    }

    fn object(&mut self) -> Result<JsonValue> {
        self.position += 1;
        let mut entries = Vec::new();
        self.skip_whitespace();
        if self.bytes.get(self.position) == Some(&b'}') {
            self.position += 1;
            return Ok(JsonValue::Object(entries));
        }
        loop {
            self.skip_whitespace();
            let key = self.string()?;
            self.skip_whitespace();
            if self.bytes.get(self.position) != Some(&b':') {
                return Err(Error::Format("expected JSON colon".to_string()));
            }
            self.position += 1;
            let value = self.value()?;
            entries.push((key, value));
            self.skip_whitespace();
            match self.bytes.get(self.position) {
                Some(b',') => self.position += 1,
                Some(b'}') => {
                    self.position += 1;
                    return Ok(JsonValue::Object(entries));
                }
                _ => return Err(Error::Format("invalid JSON object".to_string())),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_renders() {
        let value = JsonValue::parse(r#"{"input":[1,2.5,-3],"name":"x"}"#).unwrap();
        assert_eq!(value.get("name").unwrap(), &JsonValue::String("x".to_string()));
        let rendered = value.render();
        assert_eq!(JsonValue::parse(&rendered).unwrap(), value);
    }

    #[test]
    fn rejects_malformed() {
        assert!(JsonValue::parse("{").is_err());
        assert!(JsonValue::parse("[1,]").is_err());
        assert!(JsonValue::parse("nul").is_err());
    }
}
