use std::collections::{HashMap, HashSet};

use crate::{RecordId, Similarity, WordMatch};

/// What a record gains by containing every key word of the question.
///
/// Small on purpose: words only settle close calls. A larger bonus gave worse results.
const WORD_BONUS: f32 = 0.1;
/// What an item gains if the names of its place contain every key word of the question.
///
/// Larger, because nothing else says where an item is: vectors leave places out, so that they
/// can be renamed.
const PLACE_BONUS: f32 = 0.3;
/// What a record gains if the question contains one of its codes. More than everything else
/// together, because a code means exactly one thing.
const CODE_BONUS: f32 = 2.0;

/// Orders records from best to worst.
pub fn rank(
    similarities: &[Similarity],
    photo_bonuses: &[(RecordId, f32)],
    words: &[String],
    matches: &[WordMatch],
    place_matches: &[WordMatch],
    code_matches: &HashSet<RecordId>,
    record_count: u64,
) -> Vec<(RecordId, f32)> {
    let mut scores: HashMap<RecordId, f32> =
        similarities.iter().map(|s| (s.record, s.value)).collect();

    for (record, bonus) in photo_bonuses {
        *scores.entry(*record).or_default() += bonus;
    }
    add_bonus(&mut scores, WORD_BONUS, words, matches, record_count);
    add_bonus(&mut scores, PLACE_BONUS, words, place_matches, record_count);
    for record in code_matches {
        *scores.entry(*record).or_default() += CODE_BONUS;
    }

    let mut ranked: Vec<_> = scores.into_iter().collect();
    // Newest first among equals.
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.0.cmp(&a.0)));
    ranked
}

/// A match counts once, however often it is there.
fn add_bonus(
    scores: &mut HashMap<RecordId, f32>,
    bonus: f32,
    words: &[String],
    matches: &[WordMatch],
    record_count: u64,
) {
    let mut records_by_word: HashMap<&str, HashSet<RecordId>> =
        words.iter().map(|word| (word.as_str(), HashSet::new())).collect();
    for WordMatch { word, record } in matches {
        records_by_word.entry(word).or_default().insert(*record);
    }
    let weight = |records: &HashSet<RecordId>| rarity(records.len(), record_count);
    let total: f32 = records_by_word.values().map(weight).sum();
    for records in records_by_word.values() {
        for record in records {
            *scores.entry(*record).or_default() += bonus * weight(records) / total;
        }
    }
}

/// Always above 0, and larger the fewer records contain the word.
fn rarity(matching: usize, record_count: u64) -> f32 {
    (1.0 + record_count as f32 / (1.0 + matching as f32)).ln()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids<const N: usize>() -> [RecordId; N] {
        std::array::from_fn(|_| RecordId::generate())
    }

    fn similar(record: RecordId, value: f32) -> Similarity {
        Similarity { record, value }
    }

    /// Ranks for a question with the words "saw" and "4711".
    fn order<const N: usize>(
        similarities: &[Similarity],
        matches: [(&str, RecordId); N],
    ) -> Vec<RecordId> {
        let words = ["saw", "4711"].map(str::to_owned);
        let matches = matches.map(|(word, record)| WordMatch { word: word.to_owned(), record });
        let ranked = rank(similarities, &[], &words, &matches, &[], &HashSet::new(), 100);
        ranked.into_iter().map(|(id, _)| id).collect()
    }

    #[test]
    fn meaning_decides_when_it_is_clear() {
        let [near, far] = ids();
        let similarities = [similar(near, 0.6), similar(far, 0.3)];
        assert_eq!(order(&similarities, [("saw", far), ("4711", far)]), [near, far]);
    }

    #[test]
    fn words_settle_close_calls() {
        let [first, second] = ids();
        let similarities = [similar(first, 0.45), similar(second, 0.42)];
        assert_eq!(order(&similarities, [("saw", second)]), [second, first]);
    }

    #[test]
    fn rare_words_count_more() {
        let [rare, common, other] = ids();
        let similarities = [rare, common, other].map(|id| similar(id, 0.4));
        let matches = [("4711", rare), ("saw", common), ("saw", other)];
        assert_eq!(order(&similarities, matches)[0], rare);
    }

    #[test]
    fn finds_records_without_a_vector() {
        let [record] = ids();
        assert_eq!(order(&[], [("saw", record)]), [record]);
    }
}
