//! Runs models on this machine: one that turns text into vectors, and one that reads text in
//! photos.

mod embedding_gemma;
mod files;
mod label_reader;
mod runtime;

pub use embedding_gemma::EmbeddingGemma;
pub use label_reader::LabelReader;
pub use runtime::Settings;
