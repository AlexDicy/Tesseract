use crate::SecretKind;

pub type Result<T> = std::result::Result<T, Error>;

type Source = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Also returned for things that exist but that the user may not see.
    #[error("{0} not found")]
    NotFound(&'static str),
    #[error("{0} already exists")]
    AlreadyExists(&'static str),
    #[error("your role in this workspace does not allow this")]
    NotAllowed,
    #[error("{0}")]
    Invalid(&'static str),
    /// Leaves out the secret itself, so that it cannot end up in a log.
    #[error(
        "this looks like it contains {0}, so it was not saved; \
         note where you keep it instead"
    )]
    ContainsSecret(SecretKind),
    #[error("there are still things in this place")]
    PlaceNotEmpty,
    #[error("photos must be JPEG, PNG or WebP")]
    UnsupportedPhoto,
    #[error("storage failed")]
    Storage(#[source] Source),
    /// A temporary failure, such as a lost connection. Trying again may work.
    #[error("something Tesseract needs cannot be reached right now")]
    Unavailable(#[source] Source),
    #[error("the embedding model failed")]
    Model(#[source] Source),
}

impl Error {
    pub fn storage(source: impl Into<Source>) -> Self {
        Self::Storage(source.into())
    }

    pub fn unavailable(source: impl Into<Source>) -> Self {
        Self::Unavailable(source.into())
    }

    pub fn model(source: impl Into<Source>) -> Self {
        Self::Model(source.into())
    }
}
