//! Checks that the language correction of each model fits `languages.toml`.
//!
//! Needs ONNX Runtime and downloads the model. After changing the sentences, or for a new model:
//! `UPDATE_LANGUAGES=1 ORT_DYLIB_PATH=… cargo test --release --test languages -- --ignored`

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use tesseract_core::Embedder;
use tesseract_models::{SearchModel, Settings};

const SENTENCES: &str = include_str!("../languages.toml");
/// Every other language is compared with this one.
const REFERENCE: &str = "en";
/// Processors round differently.
const TOLERANCE: f32 = 0.01;

#[tokio::test]
#[ignore = "downloads the model"]
async fn embedding_gemma_4_bit() {
    check(SearchModel::EmbeddingGemma4Bit, "embedding_gemma_4_bit_languages.bin").await;
}

#[tokio::test]
#[ignore = "downloads the model"]
async fn embedding_gemma_8_bit() {
    check(SearchModel::EmbeddingGemma8Bit, "embedding_gemma_8_bit_languages.bin").await;
}

async fn check(model: SearchModel, file: &str) {
    let embedder = model.embedder(Settings {
        directory: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/models"),
        onnx_runtime: std::env::var_os("ORT_DYLIB_PATH").expect("ORT_DYLIB_PATH is set").into(),
        threads: 4,
    });
    let expected = directions(&*embedder).await.concat();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join(file);
    if std::env::var_os("UPDATE_LANGUAGES").is_some() {
        let bytes = Vec::from_iter(expected.iter().flat_map(|number| number.to_le_bytes()));
        fs::write(path, bytes).unwrap();
        return;
    }
    let bytes = fs::read(path).unwrap();
    let (saved, _) = bytes.as_chunks();
    let is_same = saved.len() == expected.len()
        && saved
            .iter()
            .zip(&expected)
            .all(|(saved, expected)| (f32::from_le_bytes(*saved) - expected).abs() < TOLERANCE);
    assert!(is_same, "{file} is out of date: run this test with UPDATE_LANGUAGES=1");
}

/// The average difference between the sentences of each language and the same ones in the
/// reference, without what an earlier language already covers.
async fn directions(embedder: &dyn Embedder) -> Vec<Vec<f32>> {
    let mut languages: BTreeMap<String, Vec<String>> = toml::from_str(SENTENCES).unwrap();
    let reference = languages.remove(REFERENCE).unwrap();
    let reference_sum = sum(embedder, &reference).await;

    let mut directions: Vec<Vec<f32>> = Vec::new();
    for (language, sentences) in languages {
        assert_eq!(sentences.len(), reference.len(), "{language} has other sentences");
        let mut direction = sum(embedder, &sentences).await;
        subtract(&mut direction, 1.0, &reference_sum);
        for earlier in &directions {
            let share = dot(&direction, earlier);
            subtract(&mut direction, share, earlier);
        }
        let length = dot(&direction, &direction).sqrt();
        directions.push(direction.iter().map(|value| value / length).collect());
    }
    directions
}

async fn sum(embedder: &dyn Embedder, sentences: &[String]) -> Vec<f32> {
    let mut sum = Vec::new();
    for sentence in sentences {
        let vector = embedder.embed_record(sentence).await.unwrap();
        sum.resize(vector.len(), 0.0);
        subtract(&mut sum, -1.0, &vector);
    }
    sum
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

fn subtract(from: &mut [f32], times: f32, vector: &[f32]) {
    for (value, other) in from.iter_mut().zip(vector) {
        *value -= times * other;
    }
}
