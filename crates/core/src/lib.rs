//! Sign-in, access, saving and searching. Other crates implement [`Storage`], [`Embedder`],
//! [`PhotoEmbedder`] and [`PhotoFiles`].

mod access;
mod access_token;
mod code;
mod connected_app;
mod embedder;
mod error;
mod model;
mod people;
mod photo;
mod photo_search;
mod place;
mod ranking;
mod retry;
mod search;
mod search_models;
mod secrets;
mod serial_number;
mod service;
mod sign_in;
mod storage;
mod text_reader;
mod token;
mod transfer;
mod trash;
mod version;
mod words;
mod workspace;

pub use access::{AppAccess, AppRights, WorkspaceAccess};
pub use access_token::AccessToken;
pub use code::{Code, FoundCode};
pub use connected_app::{AppTokens, ConnectedApp};
pub use embedder::Embedder;
pub use error::{Error, Result};
pub use model::{
    AccessTokenId, CodeId, Draft, Member, Membership, PastPlace, PastStock, PhotoId, PlaceId,
    Record, RecordId, RecordPosition, Role, SearchHit, SessionId, SignInId, Stock, User, UserId,
    Version, VersionId, Workspace, WorkspaceId,
};
pub use people::Person;
pub use photo::{Checksum, MAX_PHOTO_BYTES, Photo, PhotoFiles, PhotoSize};
pub use photo_search::PhotoEmbedder;
pub use place::{Location, Place, Places};
pub use retry::retry;
pub use secrets::SecretKind;
pub use serial_number::{TextLine, serial_numbers};
pub use service::{Tesseract, valid_name};
pub use sign_in::{Invitation, Session, SignIn, SignInMethod};
pub use storage::{
    AccessTokenStorage, CodeStorage, Embedding, LastChange, PersonStorage, PhotoSearchStorage,
    PhotoStorage, PlaceStorage, SearchIndex, SearchStorage, SignInStorage, Similarity, Storage,
    TrashStorage, WordMatch, WorkspaceStorage,
};
pub use text_reader::{Pixels, TextReader};
pub use token::{Token, TokenHash};
pub use transfer::{FullRecord, outermost_first};
pub use trash::TrashedRecord;
pub use words::fold;
