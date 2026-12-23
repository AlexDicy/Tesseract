use std::collections::BTreeSet;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// English and Italian, without accents. The web page uses the same ones.
const FILLER_WORDS: &str = include_str!("filler_words.txt");

/// A pasted document must not become a question with thousands of words.
const MAX_KEY_WORDS: usize = 32;

/// The distinct words of a text, in lower case and without accents.
pub fn words(text: &str) -> BTreeSet<String> {
    simplify(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// To compare codes, which are printed and typed with different spaces and dashes. The letters O,
/// I and L become the digits that look like them.
pub fn fold(text: &str) -> String {
    let letters = simplify(text).chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    letters.replace('o', "0").replace(['i', 'l'], "1")
}

fn simplify(text: &str) -> String {
    text.nfkd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase()
}

/// The words of a question that say what it is about.
pub fn key_words(question: &str) -> Vec<String> {
    let mut words = words(question);
    for filler in FILLER_WORDS.split_whitespace() {
        words.remove(filler);
    }
    words.into_iter().take(MAX_KEY_WORDS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_words_leave_out_filler_and_accents() {
        assert_eq!(key_words("Where is the drill, my Bosch drill?"), ["bosch", "drill"]);
        assert_eq!(key_words("Dov'è l'attrezzo più caro?"), ["attrezzo", "caro", "dov"]);
        assert!(key_words("where is it?").is_empty());
    }
}
