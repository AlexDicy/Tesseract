//! Runs models on this machine: one that turns text into vectors, one that does the same with
//! photos, and one that reads text in them.

mod embedding_gemma;
mod files;
mod label_reader;
mod languages;
mod photo_model;
mod runtime;
mod search_model;

pub use label_reader::LabelReader;
pub use photo_model::PhotoModel;
pub use runtime::Settings;
pub use search_model::SearchModel;
