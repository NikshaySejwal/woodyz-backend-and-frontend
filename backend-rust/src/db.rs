use std::{future::Future, time::Duration};

use rand::Rng;

pub const OCC_SERIALIZATION_FAILURE: &str = "40001";
pub const DEFAULT_OCC_MAX_ATTEMPTS: usize = 5;

/// Returns true when a database SQLSTATE represents an Aurora DSQL optimistic
/// concurrency conflict that is safe to retry from the start of a transaction.
pub fn is_occ_retryable(sqlstate: Option<&str>) -> bool {
    matches!(sqlstate, Some(OCC_SERIALIZATION_FAILURE))
}

/// Runs a transactional operation with bounded exponential backoff + jitter on
/// Aurora DSQL OCC conflicts (`SQLSTATE 40001`).
pub async fn retry_occ<T, E, F, Fut>(
    max_attempts: usize,
    sqlstate_of: impl Fn(&E) -> Option<&str>,
    mut op: F,
) -> Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, E>>,
{
    let limit = max_attempts.max(1);
    for attempt in 1..=limit {
        match op().await {
            Ok(value) => return Ok(value),
            Err(err) if attempt < limit && is_occ_retryable(sqlstate_of(&err)) => {
                let base_ms = 25u64.saturating_mul(1u64 << (attempt - 1).min(5));
                let jitter_ms = rand::thread_rng().gen_range(0..=base_ms / 2);
                tracing::debug!(attempt, max_attempts = limit, "retrying DSQL OCC conflict");
                tokio::time::sleep(Duration::from_millis(base_ms + jitter_ms)).await;
            }
            Err(err) => return Err(err),
        }
    }
    unreachable!("loop always returns on or before final attempt")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    #[tokio::test]
    async fn retries_40001_until_success() {
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_ref = calls.clone();
        let res: Result<&str, Option<&str>> = retry_occ(
            4,
            |e| *e,
            || {
                let c = calls_ref.clone();
                async move {
                    if c.fetch_add(1, Ordering::SeqCst) < 2 {
                        Err(Some("40001"))
                    } else {
                        Ok("ok")
                    }
                }
            },
        )
        .await;
        assert_eq!(res, Ok("ok"));
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn does_not_retry_non_occ_error() {
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_ref = calls.clone();
        let res: Result<(), Option<&str>> = retry_occ(
            4,
            |e| *e,
            || {
                let c = calls_ref.clone();
                async move {
                    c.fetch_add(1, Ordering::SeqCst);
                    Err(Some("23505"))
                }
            },
        )
        .await;
        assert_eq!(res, Err(Some("23505")));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
}
