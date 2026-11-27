// SPDX-License-Identifier: MIT
#![forbid(unsafe_code)]
//! A dependency-free inference server with dynamic batching, a tiny linear
//! model, Prometheus metrics, and hardened deployment manifests.

pub mod batcher;
pub mod http;
pub mod json;
pub mod metrics;
pub mod model;
pub mod server;

use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    Format(String),
    InvalidInput(String),
    Io(String),
}

impl Error {
    pub fn input(message: impl Into<String>) -> Self {
        Self::InvalidInput(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Format(message) => write!(f, "format error: {message}"),
            Error::InvalidInput(message) => write!(f, "invalid input: {message}"),
            Error::Io(message) => write!(f, "io error: {message}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
