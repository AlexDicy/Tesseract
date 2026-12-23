use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use image::imageops::{FilterType, resize};
use image::{ImageFormat, RgbImage};
use ort::session::Session;
use ort::value::TensorRef;
use tesseract_core::{Error, PhotoEmbedder, Result};
use tokenizers::Tokenizer;
use tokio::sync::OnceCell;

use crate::files::{DownloadError, ModelFile};
use crate::runtime::{AnyError, Settings, run_blocking, tokens, with_length_1};

/// Must change together with the files, because vectors of different models do not mix.
const ID: &str = "embeddinggemma-2-q4@daa72c51";

const TOKENIZER: ModelFile = ModelFile {
    name: "embeddinggemma-2/tokenizer.json",
    url: "https://huggingface.co/onnx-community/embeddinggemma-2-ONNX/resolve/daa72c51243991dfcaf9f9137d2c573d8f7790c0/tokenizer.json",
    sha256: "4d777ef5bdc1aa36227abdfb77c3e49e7b9c892d16e1b6bda41c393504828be4",
};
const NETWORK: ModelFile = ModelFile {
    name: "embeddinggemma-2/model_q4.onnx",
    url: "https://huggingface.co/onnx-community/embeddinggemma-2-ONNX/resolve/daa72c51243991dfcaf9f9137d2c573d8f7790c0/onnx/model_q4.onnx",
    sha256: "f9eeba97acddf139b8ee2ddf04bc30dceafa88de93fadf74d7644e0d61a477a9",
};
const WEIGHTS: ModelFile = ModelFile {
    name: "embeddinggemma-2/model_q4.onnx_data",
    url: "https://huggingface.co/onnx-community/embeddinggemma-2-ONNX/resolve/daa72c51243991dfcaf9f9137d2c573d8f7790c0/onnx/model_q4.onnx_data",
    sha256: "c3975f2d1ab7a1878ae31a7d7a9b7804a827aff3800b60dfceafce21cac3df49",
};
const PHOTO_NETWORK: ModelFile = ModelFile {
    name: "embeddinggemma-2/vision_encoder_q4.onnx",
    url: "https://huggingface.co/onnx-community/embeddinggemma-2-ONNX/resolve/daa72c51243991dfcaf9f9137d2c573d8f7790c0/onnx/vision_encoder_q4.onnx",
    sha256: "7ea284226d4938f0ad921ab091f1d80a9ca699aa802984ef5cd5eec4f4761d96",
};
const PHOTO_WEIGHTS: ModelFile = ModelFile {
    name: "embeddinggemma-2/vision_encoder_q4.onnx_data",
    url: "https://huggingface.co/onnx-community/embeddinggemma-2-ONNX/resolve/daa72c51243991dfcaf9f9137d2c573d8f7790c0/onnx/vision_encoder_q4.onnx_data",
    sha256: "0a9d6c927334f152a33dd90874f65d6ea5228999abe6a450d3f7813677fa704c",
};

// The model was trained with this prefix. Photos have none.
const QUESTION_PREFIX: &str = "task: search result | query: ";

const PATCH: u32 = 16;
/// One token stands for a square of this many pixels, which is 3 by 3 patches.
const TOKEN_SIDE: u32 = 48;
/// Half as many took half the time, but found clearly fewer photos in our tests.
const MAX_PHOTO_TOKENS: u32 = 280;
const FEATURES: usize = 512;

const TEXT_START: i64 = 2;
const TEXT_END: i64 = 1;
const PHOTO_START: i64 = 255_999;
const PHOTO_TOKEN: i64 = 258_880;
const PHOTO_END: i64 = 258_882;

// Found with half of the questions in our tests, and right for the other half as well. Photos
// that show something else are mostly below the first number.
const UNRELATED: f32 = 0.639;
const CLEAR: f32 = 0.719;
const CLEAR_BONUS: f32 = 0.4;
const MAX_BONUS: f32 = 1.3 * CLEAR_BONUS;

/// [EmbeddingGemma 2](https://ai.google.dev/gemma/docs/embeddinggemma) in its 4-bit version.
///
/// The part for questions stays in memory once it was needed, and the part for photos only while
/// one is read.
pub struct PhotoModel {
    settings: Settings,
    text: OnceCell<Arc<Mutex<TextPart>>>,
}

struct TextPart {
    tokenizer: Tokenizer,
    session: Session,
}

impl PhotoModel {
    /// Downloaded and loaded when first needed.
    pub fn new(settings: Settings) -> Self {
        Self { settings, text: OnceCell::new() }
    }

    async fn text_part(&self) -> Result<Arc<Mutex<TextPart>>> {
        let load = || async {
            let settings = self.settings.clone();
            let part = run_blocking(move || TextPart::load(&settings)).await?;
            Ok::<_, Error>(Arc::new(Mutex::new(part)))
        };
        self.text.get_or_try_init(load).await.map(Arc::clone)
    }
}

#[async_trait]
impl PhotoEmbedder for PhotoModel {
    fn model(&self) -> &str {
        ID
    }

    async fn prepare(&self) -> Result<()> {
        let directory = self.settings.directory.clone();
        run_blocking(move || Ok(photo_network(&directory)?)).await?;
        self.text_part().await.map(drop)
    }

    async fn embed_photo(&self, photo: Vec<u8>) -> Result<Vec<f32>> {
        let text = self.text_part().await?;
        let settings = self.settings.clone();
        run_blocking(move || {
            let photo = image::load_from_memory_with_format(&photo, ImageFormat::Jpeg)?;
            let features = photo_features(&settings, &photo.into_rgb8())?;
            let count = features.len() / FEATURES;
            let mut tokens = vec![TEXT_START, PHOTO_START];
            tokens.extend(std::iter::repeat_n(PHOTO_TOKEN, count));
            tokens.extend([PHOTO_END, TEXT_END]);
            // Only now, so that questions do not have to wait longer than needed.
            let mut text = text.lock().unwrap_or_else(PoisonError::into_inner);
            text.run(&tokens, &features)
        })
        .await
    }

    async fn embed_question(&self, question: &str) -> Result<Vec<f32>> {
        let text = self.text_part().await?;
        let question = format!("{QUESTION_PREFIX}{question}");
        run_blocking(move || {
            let mut text = text.lock().unwrap_or_else(PoisonError::into_inner);
            text.embed(&question)
        })
        .await
    }

    fn bonus(&self, similarity: f32) -> f32 {
        let clearness = (similarity - UNRELATED) / (CLEAR - UNRELATED);
        (CLEAR_BONUS * clearness).clamp(0.0, MAX_BONUS)
    }
}

impl TextPart {
    fn load(settings: &Settings) -> std::result::Result<Self, AnyError> {
        let tokenizer = TOKENIZER.ensure(&settings.directory)?;
        WEIGHTS.ensure(&settings.directory)?;
        let network = NETWORK.ensure(&settings.directory)?;
        Ok(Self {
            tokenizer: tokenizers::from_file(tokenizer)?,
            session: settings.session()?.commit_from_file(network)?,
        })
    }

    fn embed(&mut self, text: &str) -> std::result::Result<Vec<f32>, AnyError> {
        let tokens = tokens(&self.tokenizer, text)?;
        self.run(&tokens, &[])
    }

    fn run(
        &mut self,
        tokens: &[i64],
        photo_features: &[f32],
    ) -> std::result::Result<Vec<f32>, AnyError> {
        let mask = vec![1_i64; tokens.len()];
        let shape = [1, tokens.len()];
        let photo = ([photo_features.len() / FEATURES, FEATURES], photo_features);
        let nothing = ([0, FEATURES], &[][..]);
        let outputs = self.session.run(ort::inputs![
            "input_ids" => TensorRef::from_array_view((shape, tokens))?,
            "attention_mask" => TensorRef::from_array_view((shape, mask.as_slice()))?,
            "image_features" => TensorRef::from_array_view(photo)?,
            "video_features" => TensorRef::<f32>::from_array_view(nothing)?,
            "audio_features" => TensorRef::<f32>::from_array_view(nothing)?,
        ])?;
        let (_, vector) = outputs["sentence_embedding"].try_extract_tensor::<f32>()?;
        Ok(with_length_1(vector))
    }
}

fn photo_network(directory: &Path) -> std::result::Result<PathBuf, DownloadError> {
    PHOTO_WEIGHTS.ensure(directory)?;
    PHOTO_NETWORK.ensure(directory)
}

/// Returns [`FEATURES`] numbers for each token.
fn photo_features(
    settings: &Settings,
    photo: &RgbImage,
) -> std::result::Result<Vec<f32>, AnyError> {
    let network = photo_network(&settings.directory)?;
    let (width, height) = size_for_model(photo.dimensions());
    let photo = resize(photo, width, height, FilterType::CatmullRom);
    let (values, positions) = patches(&photo);
    let count = positions.len() / 2;
    let mut session = settings.session_for_photo(&network)?;
    let outputs = session.run(ort::inputs![
        "pixel_values" => TensorRef::from_array_view(([1, count, values.len() / count], &*values))?,
        "pixel_position_ids" => TensorRef::from_array_view(([1, count, 2], &*positions))?,
    ])?;
    let (_, features) = outputs["image_features"].try_extract_tensor::<f32>()?;
    Ok(features.to_vec())
}

/// As large as the tokens allow, in almost the same proportions.
fn size_for_model((width, height): (u32, u32)) -> (u32, u32) {
    let (width, height) = (f64::from(width), f64::from(height));
    let scale = (f64::from(MAX_PHOTO_TOKENS) / (width * height)).sqrt();
    let side = |side: f64| ((side * scale) as u32).clamp(1, MAX_PHOTO_TOKENS) * TOKEN_SIDE;
    (side(width), side(height))
}

/// The colours of each patch, from 0 to 1, and its column and row.
fn patches(photo: &RgbImage) -> (Vec<f32>, Vec<i64>) {
    let (mut values, mut positions) = (Vec::new(), Vec::new());
    for row in 0..photo.height() / PATCH {
        for column in 0..photo.width() / PATCH {
            positions.extend([i64::from(column), i64::from(row)]);
            for y in row * PATCH..(row + 1) * PATCH {
                for x in column * PATCH..(column + 1) * PATCH {
                    values.extend(photo.get_pixel(x, y).0.map(|value| f32::from(value) / 255.0));
                }
            }
        }
    }
    (values, positions)
}

#[cfg(test)]
mod tests {
    use image::Rgb;

    use super::*;

    #[test]
    fn a_photo_keeps_its_proportions_within_the_limit() {
        assert_eq!(size_for_model((1_600, 1_200)), (912, 672));
        assert_eq!(size_for_model((1, 1)), (768, 768));
        assert_eq!(size_for_model((10_000, 1)), (280 * 48, 48));
    }

    #[test]
    fn patches_go_from_left_to_right() {
        let photo =
            RgbImage::from_fn(32, 16, |x, y| Rgb([if x < 16 { 0 } else { 255 }, y as u8, 0]));
        let (values, positions) = patches(&photo);
        assert_eq!(positions, [0, 0, 1, 0]);
        assert_eq!(values.len(), 2 * 16 * 16 * 3);
        assert_eq!(values[768..771], [1.0, 0.0, 0.0]);
        assert_eq!(values[768 + 48..768 + 51], [1.0, 1.0 / 255.0, 0.0]);
    }
}
