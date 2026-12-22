use std::time::Duration;

use tokio::time::sleep;

use crate::{Error, Result};

const FIRST_WAIT: Duration = Duration::from_millis(500);
const MAX_WAIT: Duration = Duration::from_secs(30);
const MAX_RETRIES: u32 = 8;

/// Repeats an operation after temporary failures, for up to about two minutes.
///
/// Only for operations that may run twice, and not while a person waits for the answer.
pub async fn retry<T, F>(mut operation: impl FnMut() -> F) -> Result<T>
where
    F: Future<Output = Result<T>>,
{
    let mut wait = FIRST_WAIT;
    for _ in 0..MAX_RETRIES {
        match operation().await {
            Err(Error::Unavailable(_)) => sleep(wait).await,
            result => return result,
        }
        wait = (wait * 2).min(MAX_WAIT);
    }
    operation().await
}

#[cfg(test)]
mod tests {
    use std::future::ready;

    use super::*;

    async fn attempts(error: fn(&'static str) -> Error, failures: u32) -> (Result<()>, u32) {
        let mut attempts = 0;
        let result = retry(|| {
            attempts += 1;
            ready(if attempts <= failures { Err(error("failed")) } else { Ok(()) })
        })
        .await;
        (result, attempts)
    }

    #[tokio::test(start_paused = true)]
    async fn repeats_only_temporary_failures() {
        assert!(matches!(attempts(Error::unavailable, 3).await, (Ok(()), 4)));
        assert!(matches!(attempts(Error::storage, 3).await, (Err(Error::Storage(_)), 1)));
    }

    #[tokio::test(start_paused = true)]
    async fn gives_up_in_the_end() {
        let (result, attempts) = attempts(Error::unavailable, u32::MAX).await;
        assert!(matches!(result, Err(Error::Unavailable(_))));
        assert_eq!(attempts, MAX_RETRIES + 1);
    }
}
