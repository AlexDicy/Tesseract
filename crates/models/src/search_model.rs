use tesseract_core::Embedder;

use crate::embedding_gemma::{Definition, EmbeddingGemma};
use crate::files::ModelFile;
use crate::runtime::Settings;

/// A model that search can use. Each has passed the search quality test.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SearchModel {
    EmbeddingGemma4Bit,
    EmbeddingGemma8Bit,
}

impl SearchModel {
    /// A model must stay here for as long as an install may still have its vectors. Without it,
    /// search would find only words until the vectors of another one are calculated.
    pub const ALL: [Self; 2] = [Self::EmbeddingGemma4Bit, Self::EmbeddingGemma8Bit];

    /// Downloaded and loaded when first needed.
    pub fn embedder(self, settings: Settings) -> Box<dyn Embedder> {
        let definition = match self {
            Self::EmbeddingGemma4Bit => &EMBEDDING_GEMMA_4_BIT,
            Self::EmbeddingGemma8Bit => &EMBEDDING_GEMMA_8_BIT,
        };
        Box::new(EmbeddingGemma::new(definition, settings))
    }
}

/// Right and wrong records overlap: with 0.3, one of seven right ones would be left out.
const MIN_SCORE: f32 = 0.25;

/// In the search quality test, notes about the same thing reached 0.42 and most others less than
/// this. Showing one too many costs less than missing the right one.
const MIN_NOTE_SCORE: f32 = 0.35;

const TOKENIZER: ModelFile = ModelFile {
    name: "tokenizer.json",
    url: "https://huggingface.co/onnx-community/embeddinggemma-300m-ONNX/resolve/5090578d9565bb06545b4552f76e6bc2c93e4a66/tokenizer.json",
    sha256: "4dda02faaf32bc91031dc8c88457ac272b00c1016cc679757d1c441b248b9c47",
};

const EMBEDDING_GEMMA_4_BIT: Definition = Definition {
    id: "embeddinggemma-300m-q4@5090578d",
    tokenizer: TOKENIZER,
    network: ModelFile {
        name: "model_q4.onnx",
        url: "https://huggingface.co/onnx-community/embeddinggemma-300m-ONNX/resolve/5090578d9565bb06545b4552f76e6bc2c93e4a66/onnx/model_q4.onnx",
        sha256: "ad1dfee81a70f7944b9b9d1cc6e48075b832881cf33fab2f2b248be78f3f0043",
    },
    weights: ModelFile {
        name: "model_q4.onnx_data",
        url: "https://huggingface.co/onnx-community/embeddinggemma-300m-ONNX/resolve/5090578d9565bb06545b4552f76e6bc2c93e4a66/onnx/model_q4.onnx_data",
        sha256: "599962c3143b040de2dd05e5975be3e9091dd067cacc6a8f7186e3203bab9e02",
    },
    languages: include_bytes!("embedding_gemma_4_bit_languages.bin"),
    min_score: MIN_SCORE,
    min_note_score: MIN_NOTE_SCORE,
};

const EMBEDDING_GEMMA_8_BIT: Definition = Definition {
    id: "embeddinggemma-300m-q8@5090578d",
    tokenizer: TOKENIZER,
    network: ModelFile {
        name: "model_quantized.onnx",
        url: "https://huggingface.co/onnx-community/embeddinggemma-300m-ONNX/resolve/5090578d9565bb06545b4552f76e6bc2c93e4a66/onnx/model_quantized.onnx",
        sha256: "172efde319fe1542dc41f31be6154910b05b78f7a861c265c4600eec906bd6d8",
    },
    weights: ModelFile {
        name: "model_quantized.onnx_data",
        url: "https://huggingface.co/onnx-community/embeddinggemma-300m-ONNX/resolve/5090578d9565bb06545b4552f76e6bc2c93e4a66/onnx/model_quantized.onnx_data",
        sha256: "705626e28e4c23c82ade34566b4197d97f534c12275fa406dfb71e9937d388c0",
    },
    languages: include_bytes!("embedding_gemma_8_bit_languages.bin"),
    min_score: MIN_SCORE,
    min_note_score: MIN_NOTE_SCORE,
};
