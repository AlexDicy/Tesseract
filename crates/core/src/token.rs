use std::fmt;

use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

/// A secret that proves who someone is. Only its hash is ever stored.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

/// A plain hash is enough, because a token is too random to guess.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenHash(pub [u8; 32]);

impl Token {
    pub fn generate() -> Self {
        Self(BASE64_URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>()))
    }

    pub fn secret(&self) -> &str {
        &self.0
    }

    pub(crate) fn hash(&self) -> TokenHash {
        TokenHash(Sha256::digest(&self.0).into())
    }

    /// Another token, which nobody can calculate without both this one and the seed.
    pub(crate) fn derive(&self, seed: &[u8; 32], purpose: &str) -> Self {
        let hash = Sha256::new().chain_update(seed).chain_update(purpose).chain_update(&self.0);
        Self(BASE64_URL_SAFE_NO_PAD.encode(hash.finalize()))
    }
}

impl From<String> for Token {
    fn from(secret: String) -> Self {
        Self(secret)
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(hidden)")
    }
}
