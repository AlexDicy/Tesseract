use std::error::Error as _;

use axum::Json;
use axum::extract::rejection::{BytesRejection, JsonRejection, PathRejection, QueryRejection};
use axum::http::StatusCode;
use axum::http::header::WWW_AUTHENTICATE;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use tesseract_core::Error;
use utoipa::ToSchema;

pub type Result<T> = std::result::Result<T, ApiError>;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error(transparent)]
    Core(#[from] Error),
    #[error("{0}")]
    InvalidRequest(String),
    #[error("sign in first")]
    NotSignedIn,
    #[error("this needs a valid access token")]
    AccessTokenRefused {
        /// Where apps learn how to get one.
        metadata: String,
    },
    #[error("this passkey could not be verified")]
    PasskeyRefused,
    #[error("this took too long; start again")]
    AttemptExpired,
    #[error("requests from other websites are not allowed")]
    OtherWebsite,
    #[error("not found")]
    NotFound,
    #[error("Tesseract cannot answer right now; try again")]
    Unavailable,
    #[error("something went wrong")]
    Internal(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// The body of every answer that is not a success
#[derive(Serialize, ToSchema)]
#[schema(as = Error)]
pub struct ErrorBody {
    pub code: ErrorCode,
    /// In English, for developers. Pages should choose their own words for each code
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    Invalid,
    ContainsSecret,
    NotSignedIn,
    PasskeyRefused,
    AttemptExpired,
    NotAllowed,
    NotFound,
    AlreadyExists,
    PlaceNotEmpty,
    UnsupportedPhoto,
    Unavailable,
    Internal,
}

impl ApiError {
    pub fn internal(error: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self::Internal(error.into())
    }

    fn status_and_code(&self) -> (StatusCode, ErrorCode) {
        match self {
            Self::InvalidRequest(_) | Self::Core(Error::Invalid(_)) => {
                (StatusCode::BAD_REQUEST, ErrorCode::Invalid)
            }
            Self::Core(Error::ContainsSecret(_)) => {
                (StatusCode::UNPROCESSABLE_ENTITY, ErrorCode::ContainsSecret)
            }
            Self::NotSignedIn | Self::AccessTokenRefused { .. } => {
                (StatusCode::UNAUTHORIZED, ErrorCode::NotSignedIn)
            }
            Self::PasskeyRefused => (StatusCode::FORBIDDEN, ErrorCode::PasskeyRefused),
            Self::AttemptExpired => (StatusCode::BAD_REQUEST, ErrorCode::AttemptExpired),
            Self::OtherWebsite | Self::Core(Error::NotAllowed) => {
                (StatusCode::FORBIDDEN, ErrorCode::NotAllowed)
            }
            Self::NotFound | Self::Core(Error::NotFound(_)) => {
                (StatusCode::NOT_FOUND, ErrorCode::NotFound)
            }
            Self::Core(Error::AlreadyExists(_)) => (StatusCode::CONFLICT, ErrorCode::AlreadyExists),
            Self::Core(Error::PlaceNotEmpty) => (StatusCode::CONFLICT, ErrorCode::PlaceNotEmpty),
            Self::Core(Error::UnsupportedPhoto) => {
                (StatusCode::UNSUPPORTED_MEDIA_TYPE, ErrorCode::UnsupportedPhoto)
            }
            Self::Unavailable | Self::Core(Error::Unavailable(_)) => {
                (StatusCode::SERVICE_UNAVAILABLE, ErrorCode::Unavailable)
            }
            Self::Internal(_) | Self::Core(Error::Storage(_) | Error::Model(_)) => {
                (StatusCode::INTERNAL_SERVER_ERROR, ErrorCode::Internal)
            }
        }
    }

    /// Logs failures of the server, with their causes. The caller only learns that it failed.
    pub fn log(&self) {
        if self.status_and_code().0.is_server_error() {
            let mut message = self.to_string();
            let mut source = self.source();
            while let Some(error) = source {
                message = format!("{message}: {error}");
                source = error.source();
            }
            tracing::error!("{message}");
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        self.log();
        let (status, code) = self.status_and_code();
        let body = Json(ErrorBody { code, message: self.to_string() });
        match self {
            Self::AccessTokenRefused { metadata } => {
                let challenge = format!("Bearer resource_metadata=\"{metadata}\"");
                (status, [(WWW_AUTHENTICATE, challenge)], body).into_response()
            }
            _ => (status, body).into_response(),
        }
    }
}

impl From<BytesRejection> for ApiError {
    fn from(rejection: BytesRejection) -> Self {
        Self::InvalidRequest(rejection.body_text())
    }
}

impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        Self::InvalidRequest(rejection.body_text())
    }
}

impl From<PathRejection> for ApiError {
    fn from(_: PathRejection) -> Self {
        Self::NotFound
    }
}

impl From<QueryRejection> for ApiError {
    fn from(rejection: QueryRejection) -> Self {
        Self::InvalidRequest(rejection.body_text())
    }
}
