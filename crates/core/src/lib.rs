//! Sign-in, access, saving and searching. Other crates implement [`Storage`] and [`Embedder`].

mod access;
mod access_token;
mod connected_app;
mod embedder;
mod error;
mod model;
mod ranking;
mod retry;
mod secrets;
mod service;
mod sign_in;
mod storage;
mod token;
mod words;

pub use access::WorkspaceAccess;
pub use access_token::AccessToken;
pub use connected_app::{AppTokens, ConnectedApp};
pub use embedder::Embedder;
pub use error::{Error, Result};
pub use model::{
    AccessTokenId, Draft, Member, Membership, Record, RecordId, RecordPosition, Role, SearchHit,
    SessionId, SignInId, User, UserId, Workspace, WorkspaceId,
};
pub use retry::retry;
pub use secrets::SecretKind;
pub use service::Tesseract;
pub use sign_in::{Invitation, Session, SignIn, SignInMethod};
pub use storage::{
    AccessTokenStorage, Embedding, SearchIndex, SignInStorage, Similarity, Storage, WordMatch,
};
pub use token::{Token, TokenHash};
