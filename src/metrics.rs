// SPDX-License-Identifier: MIT
//! Atomic counters rendered in Prometheus text format.

use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Debug, Default)]
pub struct Metrics {
    requests: AtomicU64,
    predictions: AtomicU64,
    errors: AtomicU64,
    batches: AtomicU64,
    batched_items: AtomicU64,
    max_batch: AtomicU64,
}

impl Metrics {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn inc_requests(&self) {
        self.requests.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_predictions(&self, count: u64) {
        self.predictions.fetch_add(count, Ordering::Relaxed);
    }

    pub fn inc_errors(&self) {
        self.errors.fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_batch(&self, size: u64) {
        self.batches.fetch_add(1, Ordering::Relaxed);
        self.batched_items.fetch_add(size, Ordering::Relaxed);
        let mut current = self.max_batch.load(Ordering::Relaxed);
        while size > current {
            match self.max_batch.compare_exchange(
                current,
                size,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(observed) => current = observed,
            }
        }
    }

    pub fn render(&self) -> String {
        format!(
            "# HELP serving_siren_requests_total HTTP requests received.\n\
             # TYPE serving_siren_requests_total counter\n\
             serving_siren_requests_total {}\n\
             # HELP serving_siren_predictions_total Predictions returned.\n\
             # TYPE serving_siren_predictions_total counter\n\
             serving_siren_predictions_total {}\n\
             # HELP serving_siren_errors_total Request errors.\n\
             # TYPE serving_siren_errors_total counter\n\
             serving_siren_errors_total {}\n\
             # HELP serving_siren_batches_total Batches processed.\n\
             # TYPE serving_siren_batches_total counter\n\
             serving_siren_batches_total {}\n\
             # HELP serving_siren_batched_items_total Items processed in batches.\n\
             # TYPE serving_siren_batched_items_total counter\n\
             serving_siren_batched_items_total {}\n\
             # HELP serving_siren_max_batch Largest observed batch.\n\
             # TYPE serving_siren_max_batch gauge\n\
             serving_siren_max_batch {}\n",
            self.requests.load(Ordering::Relaxed),
            self.predictions.load(Ordering::Relaxed),
            self.errors.load(Ordering::Relaxed),
            self.batches.load(Ordering::Relaxed),
            self.batched_items.load(Ordering::Relaxed),
            self.max_batch.load(Ordering::Relaxed),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counters_render() {
        let metrics = Metrics::new();
        metrics.inc_requests();
        metrics.inc_predictions(3);
        metrics.record_batch(2);
        let text = metrics.render();
        assert!(text.contains("serving_siren_requests_total 1"));
        assert!(text.contains("serving_siren_max_batch 2"));
    }
}
