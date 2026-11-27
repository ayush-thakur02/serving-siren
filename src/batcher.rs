// SPDX-License-Identifier: MIT
//! Dynamic batching worker.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::metrics::Metrics;
use crate::model::ToyModel;
use crate::{Error, Result};

#[derive(Clone, Copy, Debug)]
pub struct BatchConfig {
    pub max_batch: usize,
    pub max_wait: Duration,
}

impl Default for BatchConfig {
    fn default() -> Self {
        Self {
            max_batch: 8,
            max_wait: Duration::from_millis(5),
        }
    }
}

struct Job {
    input: Vec<f32>,
    response: mpsc::Sender<Result<Vec<f32>>>,
}

pub struct Batcher {
    sender: Option<mpsc::Sender<Job>>,
    worker: Option<JoinHandle<()>>,
    pub input_dim: usize,
    pub output_dim: usize,
}

impl Batcher {
    pub fn new(model: Arc<ToyModel>, metrics: Arc<Metrics>, config: BatchConfig) -> Result<Self> {
        if config.max_batch == 0 || config.max_wait.is_zero() {
            return Err(Error::input("batch size and wait must be positive"));
        }
        let input_dim = model.input_dim;
        let output_dim = model.output_dim;
        let (sender, receiver) = mpsc::channel::<Job>();
        let worker = thread::spawn(move || {
            while let Ok(first) = receiver.recv() {
                let mut jobs = vec![first];
                let deadline = Instant::now() + config.max_wait;
                while jobs.len() < config.max_batch {
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        break;
                    }
                    match receiver.recv_timeout(remaining) {
                        Ok(job) => jobs.push(job),
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
                metrics.record_batch(jobs.len() as u64);
                let inputs: Vec<Vec<f32>> = jobs.iter().map(|job| job.input.clone()).collect();
                match model.predict_batch(&inputs) {
                    Ok(outputs) => {
                        for (job, output) in jobs.into_iter().zip(outputs) {
                            let _ = job.response.send(Ok(output));
                        }
                    }
                    Err(error) => {
                        for job in jobs {
                            let _ = job.response.send(Err(error.clone()));
                        }
                    }
                }
            }
        });
        Ok(Self {
            sender: Some(sender),
            worker: Some(worker),
            input_dim,
            output_dim,
        })
    }

    pub fn submit(&self, input: Vec<f32>) -> Result<Vec<f32>> {
        if input.len() != self.input_dim {
            return Err(Error::input("input dimension mismatch"));
        }
        let sender = self
            .sender
            .as_ref()
            .ok_or_else(|| Error::input("batcher is shut down"))?;
        let (response, receiver) = mpsc::channel();
        sender
            .send(Job { input, response })
            .map_err(|_| Error::input("batcher is shut down"))?;
        receiver
            .recv()
            .map_err(|_| Error::input("batch worker stopped"))?
    }
}

impl Drop for Batcher {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
