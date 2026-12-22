use std::collections::{HashMap, HashSet};

use crate::{RecordId, Similarity};

/// What a record gains by containing every key word of the question.
///
/// Small on purpose: words only settle close calls. A larger bonus gave worse results.
const WORD_BONUS: f32 = 0.1;

/// Orders records from best to worst. `matches` has the records that contain each key word.
pub fn rank(
    similarities: &[Similarity],
    matches: &[HashSet<RecordId>],
    record_count: u64,
) -> Vec<(RecordId, f32)> {
    let mut scores: HashMap<RecordId, f32> =
        similarities.iter().map(|s| (s.record, s.value)).collect();

    let weights: Vec<f32> =
        matches.iter().map(|records| rarity(records.len(), record_count)).collect();
    let total: f32 = weights.iter().sum();
    for (records, weight) in matches.iter().zip(&weights) {
        for record in records {
            *scores.entry(*record).or_default() += WORD_BONUS * weight / total;
        }
    }

    let mut ranked: Vec<_> = scores.into_iter().collect();
    // Newest first among equals.
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.0.cmp(&a.0)));
    ranked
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

    fn order(ranked: &[(RecordId, f32)]) -> Vec<RecordId> {
        ranked.iter().map(|(id, _)| *id).collect()
    }

    #[test]
    fn meaning_decides_when_it_is_clear() {
        let [near, far] = ids();
        let ranked = rank(&[similar(near, 0.6), similar(far, 0.3)], &[HashSet::from([far])], 2);
        assert_eq!(order(&ranked), [near, far]);
    }

    #[test]
    fn words_settle_close_calls() {
        let [first, second] = ids();
        let ranked =
            rank(&[similar(first, 0.45), similar(second, 0.42)], &[HashSet::from([second])], 2);
        assert_eq!(order(&ranked), [second, first]);
    }

    #[test]
    fn rare_words_count_more() {
        let [common, rare, other] = ids();
        let similarities = [common, rare, other].map(|id| similar(id, 0.4));
        let matches = [HashSet::from([common, other]), HashSet::from([rare])];
        assert_eq!(order(&rank(&similarities, &matches, 100))[0], rare);
    }

    #[test]
    fn finds_records_without_a_vector() {
        let [record] = ids();
        assert_eq!(order(&rank(&[], &[HashSet::from([record])], 1)), [record]);
    }
}
