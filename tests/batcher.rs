// SPDX-License-Identifier: MIT
//! Batcher tests.

use std::sync::Arc;
use std::time::Duration;

use serving_siren::batcher::{BatchConfig, Batcher};
use serving_siren::metrics::Metrics;
use serving_siren::model::ToyModel;

#[test]
fn batches_requests_and_returns_outputs() {
    let model = Arc::new(ToyModel::random(3, 2, 9).unwrap());
    let metrics = Arc::new(Metrics::new());
    let batcher = Batcher::new(
        model,
        Arc::clone(&metrics),
        BatchConfig {
            max_batch: 4,
            max_wait: Duration::from_millis(20),
        },
    )
    .unwrap();
    let first = batcher.submit(vec![1.0, 2.0, 3.0]).unwrap();
    let second = batcher.submit(vec![0.0, 1.0, 0.0]).unwrap();
    assert_eq!(first.len(), 2);
    assert_eq!(second.len(), 2);
    assert!(first.iter().all(|value| value.is_finite()));
    let rendered = metrics.render();
    assert!(rendered.contains("serving_siren_batches_total"));
}

#[test]
fn rejects_wrong_dimensions() {
    let model = Arc::new(ToyModel::random(2, 1, 1).unwrap());
    let metrics = Arc::new(Metrics::new());
    let batcher = Batcher::new(
        model,
        metrics,
        BatchConfig {
            max_batch: 2,
            max_wait: Duration::from_millis(5),
        },
    )
    .unwrap();
    assert!(batcher.submit(vec![1.0]).is_err());
}
