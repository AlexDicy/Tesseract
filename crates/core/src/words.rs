use std::collections::HashSet;

/// English and Italian.
const FILLER_WORDS: &str = "\
    a about am an and any are as at be been by can could did do does for from had has have how i \
    if in is it its me my need of on one or our should so some something that the their them \
    there these they this those to use want was we were what when where which who why will with \
    would you your \
    ad agli ai al alla alle allo anche c ce che chi ci col come con cosa cui d da dagli dai dal \
    dalla dalle degli dei del dell della delle dello di dove due e è ed era fra gli ha hai hanno \
    ho i il io l la le lo ma mi mia mie miei mio ne negli nei nel nell nella nelle non o per più \
    qual quale quali qualcosa quando quella quelle quelli quello questa queste questi questo se \
    si sono sta su sua sue sugli sui sul sull sulla sulle suo tra un una uno";

/// Each word is a database query, so a pasted document must not become a question.
const MAX_WORDS: usize = 32;

pub fn key_words(question: &str) -> Vec<String> {
    let filler: HashSet<&str> = FILLER_WORDS.split_whitespace().collect();
    let mut seen = HashSet::new();
    question
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty() && !filler.contains(word))
        .filter(|word| seen.insert(word.to_string()))
        .take(MAX_WORDS)
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_filler_words_and_repeats() {
        assert_eq!(key_words("Where is the drill, my Bosch drill?"), ["drill", "bosch"]);
    }

    #[test]
    fn handles_italian() {
        assert_eq!(key_words("Dov'è l'attrezzo per la città?"), ["dov", "attrezzo", "città"]);
    }

    #[test]
    fn can_be_empty() {
        assert!(key_words("where is it?").is_empty());
    }

    #[test]
    fn is_limited() {
        let question: String = (0..100).map(|n| format!("word{n} ")).collect();
        assert_eq!(key_words(&question).len(), MAX_WORDS);
    }
}
