use std::collections::BTreeSet;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// English and Italian, without accents.
const FILLER_WORDS: &str = "\
    a about am an and any are as at be been by can could did do does for from had has have how i \
    if in is it its me my need of on one or our should so some something that the their them \
    there these they this those to use want was we were what when where which who why will with \
    would you your \
    ad agli ai al alla alle allo anche c ce che chi ci col come con cosa cui d da dagli dai dal \
    dalla dalle degli dei del dell della delle dello di dove due e ed era fra gli ha hai hanno ho \
    il io l la le lo ma mi mia mie miei mio ne negli nei nel nell nella nelle non o per piu qual \
    quale quali qualcosa quando quella quelle quelli quello questa queste questi questo se si \
    sono sta su sua sue sugli sui sul sull sulla sulle suo tra un una uno";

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
