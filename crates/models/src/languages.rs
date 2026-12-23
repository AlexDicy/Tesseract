/// How much of the language is taken out of a question. At 1, the right record came first more
/// often across languages, but less often within one.
const STRENGTH: f32 = 0.5;

/// Makes the language of a question count less, because a model tends to find records in the
/// same language first.
///
/// Holds the directions in which the vectors of one model differ between languages. They are
/// calculated from `languages.toml` by the test `languages`, and have length 1 and right angles
/// to each other.
pub struct LanguageCorrection {
    directions: Vec<Vec<f32>>,
}

impl LanguageCorrection {
    /// Reads directions with this many numbers each.
    pub fn from_bytes(bytes: &[u8], dimensions: usize) -> Self {
        let (numbers, _) = bytes.as_chunks();
        let numbers = Vec::from_iter(numbers.iter().map(|number| f32::from_le_bytes(*number)));
        Self { directions: numbers.chunks_exact(dimensions).map(<[f32]>::to_vec).collect() }
    }

    /// The result no longer has length 1.
    pub fn apply(&self, question: &mut [f32]) {
        for direction in &self.directions {
            let share: f32 = question.iter().zip(direction).map(|(a, b)| a * b).sum();
            for (value, direction) in question.iter_mut().zip(direction) {
                *value -= STRENGTH * share * direction;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_out_half_of_the_language() {
        let bytes: Vec<u8> =
            [0.0, 1.0, 0.0, 0.0, 0.0, 1.0_f32].iter().flat_map(|n| n.to_le_bytes()).collect();
        let mut question = [0.6, 0.8, -0.2];
        LanguageCorrection::from_bytes(&bytes, 3).apply(&mut question);
        assert_eq!(question, [0.6, 0.4, -0.1]);
    }
}
