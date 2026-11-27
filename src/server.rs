// SPDX-License-Identifier: MIT
//! HTTP server, thread pool, routes, and graceful shutdown.

use std::io::BufReader;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::batcher::{BatchConfig, Batcher};
use crate::http::{self, Request, Response};
use crate::json::JsonValue;
use crate::metrics::Metrics;
use crate::model::ToyModel;
use crate::{Error, Result};

#[derive(Clone, Copy, Debug)]
pub struct ServerConfig {
    pub addr: SocketAddr,
    pub max_batch: usize,
    pub max_wait: Duration,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            addr: "127.0.0.1:8080".parse().expect("valid default address"),
            max_batch: 8,
            max_wait: Duration::from_millis(5),
        }
    }
}

type Job = Box<dyn FnOnce() + Send + 'static>;

struct ThreadPool {
    sender: Option<Sender<Job>>,
    workers: Vec<JoinHandle<()>>,
}

impl ThreadPool {
    fn new(size: usize) -> Result<Self> {
        if size == 0 {
            return Err(Error::input("thread pool size must be positive"));
        }
        let (sender, receiver) = mpsc::channel::<Job>();
        let receiver = Arc::new(std::sync::Mutex::new(receiver));
        let mut workers = Vec::with_capacity(size);
        for _ in 0..size {
            let receiver = Arc::clone(&receiver);
            workers.push(thread::spawn(move || loop {
                let job = {
                    let guard = match receiver.lock() {
                        Ok(guard) => guard,
                        Err(_) => return,
                    };
                    guard.recv()
                };
                match job {
                    Ok(job) => job(),
                    Err(_) => return,
                }
            }));
        }
        Ok(Self {
            sender: Some(sender),
            workers,
        })
    }

    fn execute(&self, job: Job) {
        if let Some(sender) = &self.sender {
            let _ = sender.send(job);
        }
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        self.sender.take();
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

pub struct ServerHandle {
    addr: SocketAddr,
    shutdown: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl ServerHandle {
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn stop(mut self) -> Result<()> {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            join.join()
                .map_err(|_| Error::input("server thread panicked"))?;
        }
        Ok(())
    }

    pub fn wait(mut self) -> Result<()> {
        if let Some(join) = self.join.take() {
            join.join()
                .map_err(|_| Error::input("server thread panicked"))?;
        }
        Ok(())
    }
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

pub fn start(config: ServerConfig, model: ToyModel) -> Result<ServerHandle> {
    if config.max_batch == 0 || config.max_wait.is_zero() {
        return Err(Error::input("batch configuration must be positive"));
    }
    let listener =
        TcpListener::bind(config.addr).map_err(|error| Error::Io(error.to_string()))?;
    listener
        .set_nonblocking(true)
        .map_err(|error| Error::Io(error.to_string()))?;
    let addr = listener
        .local_addr()
        .map_err(|error| Error::Io(error.to_string()))?;
    let metrics = Arc::new(Metrics::new());
    let model = Arc::new(model);
    let batcher = Arc::new(Batcher::new(
        Arc::clone(&model),
        Arc::clone(&metrics),
        BatchConfig {
            max_batch: config.max_batch,
            max_wait: config.max_wait,
        },
    )?);
    let shutdown = Arc::new(AtomicBool::new(false));
    let thread_shutdown = Arc::clone(&shutdown);
    let thread_metrics = Arc::clone(&metrics);
    let join = thread::spawn(move || {
        let pool = match ThreadPool::new(4) {
            Ok(pool) => pool,
            Err(_) => return,
        };
        while !thread_shutdown.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let batcher = Arc::clone(&batcher);
                    let metrics = Arc::clone(&thread_metrics);
                    let model = Arc::clone(&model);
                    pool.execute(Box::new(move || {
                        handle_connection(stream, batcher, metrics, model);
                    }));
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(2));
                }
                Err(_) => break,
            }
        }
    });
    Ok(ServerHandle {
        addr,
        shutdown,
        join: Some(join),
    })
}

fn handle_connection(
    mut stream: TcpStream,
    batcher: Arc<Batcher>,
    metrics: Arc<Metrics>,
    model: Arc<ToyModel>,
) {
    metrics.inc_requests();
    let mut reader = match stream.try_clone() {
        Ok(clone) => BufReader::new(clone),
        Err(_) => {
            metrics.inc_errors();
            return;
        }
    };
    let response = match http::read_request(&mut reader) {
        Ok(request) => route(&request, &batcher, &metrics, &model),
        Err(error) => {
            metrics.inc_errors();
            Response::bad_request(&error.to_string())
        }
    };
    if response.status >= 400 {
        metrics.inc_errors();
    }
    let _ = http::write_response(&mut stream, &response);
}

fn route(
    request: &Request,
    batcher: &Batcher,
    metrics: &Metrics,
    model: &ToyModel,
) -> Response {
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/healthz") => Response::ok_text("ok\n"),
        ("GET", "/readyz") => Response::ok_text("ready\n"),
        ("GET", "/metrics") => Response::ok_text(metrics.render()),
        ("GET", "/v1/info") => Response::ok_json(format!(
            "{{\"input_dim\":{},\"output_dim\":{}}}",
            model.input_dim, model.output_dim
        )),
        ("POST", "/v1/predict") => predict(request, batcher, metrics),
        _ => Response::not_found(),
    }
}

fn predict(request: &Request, batcher: &Batcher, metrics: &Metrics) -> Response {
    let body = match std::str::from_utf8(&request.body) {
        Ok(body) => body,
        Err(_) => return Response::bad_request("body is not UTF-8"),
    };
    let value = match JsonValue::parse(body) {
        Ok(value) => value,
        Err(error) => return Response::bad_request(&error.to_string()),
    };
    let Some(input_value) = value.get("input") else {
        return Response::bad_request("missing input field");
    };
    let Some(inputs) = input_value.as_array() else {
        return Response::bad_request("input must be an array");
    };
    let mut input = Vec::with_capacity(inputs.len());
    for entry in inputs {
        match entry.as_f64() {
            Some(value) => input.push(value as f32),
            None => return Response::bad_request("input values must be numbers"),
        }
    }
    if input.len() != batcher.input_dim {
        return Response::bad_request("input dimension mismatch");
    }
    match batcher.submit(input) {
        Ok(output) => {
            metrics.inc_predictions(1);
            let values = output
                .into_iter()
                .map(|value| JsonValue::Number(f64::from(value)))
                .collect();
            Response::ok_json(JsonValue::Object(vec![(
                "output".to_string(),
                JsonValue::Array(values),
            )])
            .render())
        }
        Err(error) => Response::bad_request(&error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn request(addr: SocketAddr, payload: &str) -> String {
        let mut stream = TcpStream::connect(addr).unwrap();
        stream.write_all(payload.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }

    #[test]
    fn serves_health_and_predictions() {
        let model = ToyModel::random(2, 1, 3).unwrap();
        let handle = start(
            ServerConfig {
                addr: "127.0.0.1:0".parse().unwrap(),
                max_batch: 4,
                max_wait: Duration::from_millis(10),
            },
            model,
        )
        .unwrap();
        let addr = handle.addr();
        let health = request(
            addr,
            "GET /healthz HTTP/1.1\r\nHost: localhost\r\n\r\n",
        );
        assert!(health.starts_with("HTTP/1.1 200"));
        let body = "{\"input\":[1.0,2.0]}";
        let predict = request(
            addr,
            &format!(
                "POST /v1/predict HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                body.len(),
                body
            ),
        );
        assert!(predict.starts_with("HTTP/1.1 200"));
        assert!(predict.contains("\"output\""));
        handle.stop().unwrap();
    }
}
