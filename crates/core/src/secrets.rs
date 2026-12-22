//! Catches common mistakes, such as a pasted key. It cannot recognise passwords.

use std::fmt;
use std::sync::LazyLock;

use bip39::Language;
use regex::RegexSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretKind {
    PrivateKey,
    AccessKey,
    RecoveryPhrase,
}

impl fmt::Display for SecretKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::PrivateKey => "a private key",
            Self::AccessKey => "an access key or token",
            Self::RecoveryPhrase => "a recovery phrase",
        })
    }
}

const MIN_PHRASE_WORDS: usize = 12;

static PRIVATE_KEYS: LazyLock<RegexSet> = LazyLock::new(|| {
    patterns(&[
        r"-----BEGIN [A-Z ]*PRIVATE KEY",
        r"\b[xyz]prv[1-9A-HJ-NP-Za-km-z]{100,}", // extended private key (BIP 32)
    ])
});

static ACCESS_KEYS: LazyLock<RegexSet> = LazyLock::new(|| {
    patterns(&[
        r"\bAKIA[0-9A-Z]{16}\b",               // AWS
        r"\bgh[oprsu]_[0-9A-Za-z]{36}",        // GitHub
        r"\bgithub_pat_[0-9A-Za-z_]{22}",      // GitHub, fine-grained
        r"\bAIza[0-9A-Za-z_-]{35}",            // Google
        r"\bsk-[0-9A-Za-z_-]*[0-9A-Za-z]{20}", // Anthropic, OpenAI and others
        r"\bxox[abeoprs]-[0-9A-Za-z-]{10}",    // Slack
    ])
});

fn patterns(patterns: &[&str]) -> RegexSet {
    RegexSet::new(patterns).expect("the patterns are valid")
}

pub fn find_secret(text: &str) -> Option<SecretKind> {
    if PRIVATE_KEYS.is_match(text) {
        Some(SecretKind::PrivateKey)
    } else if ACCESS_KEYS.is_match(text) {
        Some(SecretKind::AccessKey)
    } else if has_recovery_phrase(text) {
        Some(SecretKind::RecoveryPhrase)
    } else {
        None
    }
}

/// Looks for many words in a row from a BIP 39 list. The lists leave out words like "the" and
/// "in", so normal sentences pass. The checksum is ignored, because a phrase with a typing
/// mistake is still a secret.
fn has_recovery_phrase(text: &str) -> bool {
    let text = text.to_lowercase();
    [Language::English, Language::Italian].into_iter().any(|language| {
        let mut in_a_row = 0;
        text.split(|c: char| !c.is_alphabetic()).filter(|word| !word.is_empty()).any(|word| {
            let listed = language.find_word(word).is_some();
            in_a_row = if listed { in_a_row + 1 } else { 0 };
            in_a_row == MIN_PHRASE_WORDS
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Assembled from parts, so that secret scanners do not report this file.

    #[test]
    fn finds_keys() {
        let private = ["-----BEGIN OPENSSH ", "PRIVATE KEY-----"].concat();
        assert_eq!(find_secret(&private), Some(SecretKind::PrivateKey));

        let token = ["the token is ghp", "_", &"a1B2".repeat(9)].concat();
        assert_eq!(find_secret(&token), Some(SecretKind::AccessKey));
    }

    #[test]
    fn finds_recovery_phrases_however_they_are_written() {
        let english = "abandon ".repeat(11) + "about";
        let numbered: String = (1..=12).map(|n| format!("{n}. Zoo\n")).collect();
        let italian = "keep this: ".to_owned() + &"abaco ".repeat(12);
        for phrase in [&english, &numbered, &italian] {
            assert_eq!(find_secret(phrase), Some(SecretKind::RecoveryPhrase));
        }
    }

    #[test]
    fn accepts_notes_about_secrets() {
        for note in [
            "The recovery phrase is on paper in the safe",
            "The bike lock combination is in the password manager",
            "abandon ability able about above absent absorb abstract absurd abuse access",
            "Il contratto internet scade a giugno, poi il prezzo aumenta",
        ] {
            assert_eq!(find_secret(note), None, "{note}");
        }
    }
}
