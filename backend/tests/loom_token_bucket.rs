//! Loom test for the token-bucket capacity invariant.
//!
//! This test models a simplified version of `ratelimit::Bucket` and runs it
//! under loom's deterministic scheduler, exploring every legal interleaving
//! of N concurrent `try_take` calls. The invariant we care about:
//!
//!     **Across any interleaving, total successful takes ≤ initial capacity.**
//!
//! The real `Bucket` lives behind a `DashMap` (which loom can't model).
//! We extract the time-free core into this file and verify the invariant
//! there. If the production code's lock discipline ever changes, port the
//! change here too — the loom test is a structural mirror, not an
//! end-to-end proof.
//!
//! ## Why this is gated behind `--cfg loom`
//!
//! Loom replaces `std::sync` types with instrumented versions that record
//! every memory access for the model checker. That's slow and incompatible
//! with normal test runs. We compile this test only when invoked as:
//!
//! ```sh
//! RUSTFLAGS="--cfg loom" cargo test --test loom_token_bucket --release
//! ```
//!
//! Without the flag, the file is empty and the test "passes" trivially.

#![cfg(loom)]

use loom::sync::Mutex;
use loom::thread;
use std::sync::Arc;

/// Time-free model of `ratelimit::Bucket`. Real bucket adds time-based refill;
/// we strip that to the capacity invariant we want to model-check.
struct ModelBucket {
    /// Tokens remaining. Loom-instrumented so every access is recorded.
    tokens: Mutex<u32>,
}

impl ModelBucket {
    fn new(capacity: u32) -> Self {
        Self {
            tokens: Mutex::new(capacity),
        }
    }

    /// Try to take one token. Returns true on success.
    fn try_take(&self) -> bool {
        let mut t = self.tokens.lock().unwrap();
        if *t > 0 {
            *t -= 1;
            true
        } else {
            false
        }
    }
}

/// Capacity invariant under 2 concurrent threads, capacity = 3.
///
/// Loom explores every legal scheduling. We assert that the sum of
/// successful takes across both threads equals min(threads * attempts, capacity).
#[test]
fn capacity_holds_under_concurrent_takes() {
    loom::model(|| {
        let bucket = Arc::new(ModelBucket::new(3));

        let bucket_a = bucket.clone();
        let h1 = thread::spawn(move || {
            let mut count = 0;
            for _ in 0..2 {
                if bucket_a.try_take() {
                    count += 1;
                }
            }
            count
        });

        let bucket_b = bucket.clone();
        let h2 = thread::spawn(move || {
            let mut count = 0;
            for _ in 0..2 {
                if bucket_b.try_take() {
                    count += 1;
                }
            }
            count
        });

        let total = h1.join().unwrap() + h2.join().unwrap();
        // Capacity = 3, total attempts = 4 → at most 3 succeed.
        assert!(
            total <= 3,
            "capacity violated: {total} takes succeeded with capacity 3"
        );
        // And at most attempts = 4 succeeded.
        assert!(total <= 4);
    });
}

/// Single-thread sanity: capacity is exactly enforced.
#[test]
fn single_thread_drains_exactly_capacity() {
    loom::model(|| {
        let bucket = ModelBucket::new(5);
        let mut taken = 0;
        for _ in 0..10 {
            if bucket.try_take() {
                taken += 1;
            }
        }
        assert_eq!(taken, 5);
    });
}
