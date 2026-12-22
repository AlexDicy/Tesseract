//! Access, saving and searching. Other crates implement [`Storage`] and [`Embedder`].

mod access;
mod embedder;
mod error;
mod model;
mod ranking;
mod retry;
mod secrets;
mod service;
mod storage;
mod words;

pub use access::WorkspaceAccess;
pub use embedder::Embedder;
pub use error::{Error, Result};
pub use model::{
    Draft, Membership, Record, RecordId, Role, SearchHit, User, UserId, Workspace, WorkspaceId,
};
pub use secrets::SecretKind;
pub use service::Tesseract;
pub use storage::{Embedding, SearchIndex, Similarity, Storage, WordMatch};
