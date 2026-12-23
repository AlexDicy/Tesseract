//! The photos are in the public domain, by Rachel Michetti (coffee), Stefan van der Walt (cat) and
//! SpaceX (rocket).

use std::path::PathBuf;

use tesseract_core::PhotoEmbedder;
use tesseract_models::{PhotoModel, Settings};

const PHOTOS: [&[u8]; 3] = [
    include_bytes!("photos/coffee.jpg"),
    include_bytes!("photos/cat.jpg"),
    include_bytes!("photos/rocket.jpg"),
];
/// In the order of the photos.
const QUESTIONS: [[&str; 2]; 3] = [
    ["a red cup with a spoon", "una tazza rossa con un cucchiaino"],
    ["ginger cat", "gatto rosso"],
    ["a rocket at night", "un razzo di notte"],
];

#[tokio::test]
#[ignore = "downloads the model"]
async fn finds_the_photo_that_shows_it() {
    let model = PhotoModel::new(Settings {
        directory: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/models"),
        onnx_runtime: std::env::var_os("ORT_DYLIB_PATH").expect("ORT_DYLIB_PATH is set").into(),
        threads: 4,
    });
    model.prepare().await.unwrap();
    let mut photos = Vec::new();
    for photo in PHOTOS {
        photos.push(model.embed_photo(photo.to_vec()).await.unwrap());
    }
    for (expected, questions) in QUESTIONS.iter().enumerate() {
        for question in questions {
            let question_vector = model.embed_question(question).await.unwrap();
            for (position, photo) in photos.iter().enumerate() {
                let similarity = question_vector.iter().zip(photo).map(|(a, b)| a * b).sum();
                let bonus = model.bonus(similarity);
                println!("{question}: photo {position} {similarity:.3}, bonus {bonus:.2}");
                assert_eq!(bonus > 0.1, position == expected, "{question}, photo {position}");
            }
        }
    }
}
