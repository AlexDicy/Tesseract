//! Asks the real model the questions in `tests/search_quality`.
//!
//! Needs ONNX Runtime and downloads the model:
//! `ORT_DYLIB_PATH=… cargo test --release --test search_quality -- --ignored --nocapture`

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::slice;
use std::sync::Arc;

use serde::Deserialize;
use tesseract_core::{Draft, RecordId, SearchHit, Stock, Tesseract};
use tesseract_models::{EmbeddingGemma, LabelReader, Settings};
use tesseract_photos::PhotoFolder;
use tesseract_storage::SqliteStorage;

const RECORDS: &str = include_str!("../../../tests/search_quality/records.toml");
const QUESTIONS: &str = include_str!("../../../tests/search_quality/questions.toml");
const NEW_ITEMS: &str = include_str!("../../../tests/search_quality/new_items.toml");
const NEW_NOTES: &str = include_str!("../../../tests/search_quality/new_notes.toml");
/// As many as the web page shows.
const SIMILAR: usize = 3;

#[derive(Deserialize)]
struct TestRecord {
    text: String,
    context: Option<String>,
    /// Makes it an item.
    place: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct Group {
    minimum: f64,
    /// Each with the names of the records that are right, or nothing if none should be found.
    questions: Vec<(String, String)>,
}

#[tokio::test]
#[ignore = "downloads the model"]
async fn finds_the_right_record() {
    let directory = tempfile::tempdir().unwrap();
    let storage =
        SqliteStorage::open(&directory.path().join("test.db"), directory.path()).await.unwrap();
    let models = Settings {
        directory: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/models"),
        onnx_runtime: std::env::var_os("ORT_DYLIB_PATH").expect("ORT_DYLIB_PATH is set").into(),
        threads: 4,
    };
    let embedder = EmbeddingGemma::new(models.clone());
    let label_reader = Arc::new(LabelReader::new(models));
    let photos = PhotoFolder::new(directory.path().join("photos"), label_reader);
    let tesseract = Tesseract::new(Arc::new(storage), Arc::new(embedder), Arc::new(photos));
    let user = tesseract.create_user("Ada").await.unwrap();
    let workspace = tesseract.workspaces(&user).await.unwrap().remove(0).workspace;
    let access = tesseract.open_workspace(&user, workspace.id).await.unwrap();

    let records: BTreeMap<String, TestRecord> = toml::from_str(RECORDS).unwrap();
    let mut ids = BTreeMap::new();
    for (name, TestRecord { text, context, place }) in records {
        let id = RecordId::generate();
        let mut stock = Vec::new();
        if let Some(path) = place {
            let place = Some(tesseract.place_named(&access, &path).await.unwrap());
            stock.push(Stock { count: 1, place });
        }
        tesseract
            .save(&access, id, Draft { text, context, stock, photos: Vec::new() })
            .await
            .unwrap();
        ids.insert(name, id);
    }

    let accesses = slice::from_ref(&access);
    let mut too_low = check(QUESTIONS, &ids, async |question| {
        tesseract.search(accesses, question, 1).await.unwrap()
    })
    .await;
    too_low.extend(
        check(NEW_ITEMS, &ids, async |name| {
            tesseract.similar_items(accesses, name, SIMILAR).await.unwrap()
        })
        .await,
    );
    too_low.extend(
        check(NEW_NOTES, &ids, async |text| {
            tesseract.similar_notes(accesses, text, SIMILAR).await.unwrap()
        })
        .await,
    );
    assert!(too_low.is_empty(), "search got worse: {too_low:?}");
}

/// Returns the groups in which too few questions found one of the right records.
async fn check(
    groups: &str,
    ids: &BTreeMap<String, RecordId>,
    ask: impl AsyncFn(&str) -> Vec<SearchHit>,
) -> Vec<String> {
    let groups: BTreeMap<String, Group> = toml::from_str(groups).unwrap();
    let mut too_low = Vec::new();
    for (name, Group { minimum, questions }) in groups {
        let mut found = 0;
        for (question, expected) in &questions {
            let hits = ask(question).await;
            let is_right = |hit: &SearchHit| {
                expected.split_whitespace().any(|name| hit.record.id == ids[name])
            };
            if hits.iter().any(is_right) || (hits.is_empty() && expected.is_empty()) {
                found += 1;
            } else {
                println!("  {question} -> {:?}", hits.first().map(|hit| &hit.record.text));
            }
        }
        println!("{name}: {found} of {}", questions.len());
        if f64::from(found) < minimum * questions.len() as f64 {
            too_low.push(name);
        }
    }
    too_low
}
