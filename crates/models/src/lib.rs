//! Runs models on this machine: one that turns text into vectors, and one that reads text in
//! photos.

mod embedding_gemma;
mod files;
mod label_reader;
mod languages;
mod runtime;
mod search_model;

pub use label_reader::LabelReader;
pub use runtime::Settings;
pub use search_model::SearchModel;
