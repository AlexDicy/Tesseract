use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tesseract_core::Token;

const LIFETIME: Duration = Duration::from_secs(5 * 60);
/// Anyone can start to sign in, so there must be a limit.
const MAX_ATTEMPTS: usize = 10_000;

/// What the server has to remember between the two steps of signing in.
///
/// Only in memory: after a restart, people just start again.
pub struct Attempts<T>(Mutex<HashMap<String, (Instant, T)>>);

impl<T> Default for Attempts<T> {
    fn default() -> Self {
        Self(Mutex::default())
    }
}

impl<T> Attempts<T> {
    /// Returns the secret that finishes the attempt.
    pub fn start(&self, value: T) -> String {
        let secret = Token::generate().secret().to_owned();
        let mut attempts = self.lock();
        attempts.retain(|_, (started, _)| started.elapsed() < LIFETIME);
        if attempts.len() >= MAX_ATTEMPTS {
            let oldest = attempts.iter().min_by_key(|(_, (started, _))| *started);
            if let Some(secret) = oldest.map(|(secret, _)| secret.clone()) {
                attempts.remove(&secret);
            }
        }
        attempts.insert(secret.clone(), (Instant::now(), value));
        secret
    }

    /// Works once.
    pub fn finish(&self, secret: &str) -> Option<T> {
        let (started, value) = self.lock().remove(secret)?;
        (started.elapsed() < LIFETIME).then_some(value)
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, (Instant, T)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
