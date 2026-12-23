use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tesseract_core::{SessionId, Tesseract};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::extract::{Json as Body, Path};
use crate::error::Result;
use crate::session::SignedIn;

/// The person who is signed in
#[derive(Serialize, ToSchema)]
pub struct User {
    id: Uuid,
    name: String,
}

impl From<tesseract_core::User> for User {
    fn from(user: tesseract_core::User) -> Self {
        Self { id: user.id.0, name: user.name }
    }
}

/// The person who is signed in, and what they may do
#[derive(Serialize, ToSchema)]
pub struct Me {
    #[serde(flatten)]
    user: User,
    /// Whether they may add people
    is_administrator: bool,
}

#[derive(Deserialize, ToSchema)]
pub struct NewName {
    #[schema(max_length = 64)]
    name: String,
}

/// A browser that is signed in
#[derive(Serialize, ToSchema)]
pub struct Session {
    id: Uuid,
    /// What the browser said about itself when signing in
    user_agent: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    /// Accurate to an hour
    #[serde(with = "time::serde::rfc3339")]
    last_used_at: OffsetDateTime,
    /// Whether it is the session that this request comes from
    current: bool,
}

#[derive(Serialize, ToSchema)]
pub struct ServerVersion {
    #[schema(example = "1.2.3")]
    version: &'static str,
}

/// Check that the server and its database work
#[utoipa::path(get, path = "/api/health", tag = "server", security(()),
    responses((status = NO_CONTENT, description = "All is well")))]
pub async fn health(State(tesseract): State<Tesseract>) -> Result<StatusCode> {
    tesseract.check().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Which version of Tesseract the server runs
#[utoipa::path(get, path = "/api/version", tag = "server",
    responses((status = OK, body = ServerVersion)))]
pub async fn version(_: SignedIn) -> Json<ServerVersion> {
    Json(ServerVersion { version: env!("CARGO_PKG_VERSION") })
}

/// Who is signed in
#[utoipa::path(get, path = "/api/me", tag = "account",
    responses((status = OK, body = Me)))]
pub async fn me(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
) -> Result<Json<Me>> {
    describe(&tesseract, session.user).await
}

/// Change your name
///
/// Others use it to share workspaces with you. Nothing else depends on it.
#[utoipa::path(put, path = "/api/me", tag = "account",
    request_body = NewName,
    responses((status = OK, body = Me)))]
pub async fn rename(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
    Body(NewName { name }): Body<NewName>,
) -> Result<Json<Me>> {
    let user = tesseract.rename_user(&session.user, &name).await?;
    describe(&tesseract, user).await
}

async fn describe(tesseract: &Tesseract, user: tesseract_core::User) -> Result<Json<Me>> {
    let is_administrator = tesseract.is_administrator(&user).await?;
    Ok(Json(Me { user: user.into(), is_administrator }))
}

/// List your sessions, last used first
#[utoipa::path(get, path = "/api/sessions", tag = "account",
    responses((status = OK, body = Vec<Session>)))]
pub async fn sessions(
    State(tesseract): State<Tesseract>,
    SignedIn(current): SignedIn,
) -> Result<Json<Vec<Session>>> {
    let sessions = tesseract.sessions(&current.user).await?;
    let sessions = sessions.into_iter().map(|session| Session {
        id: session.id.0,
        user_agent: session.user_agent,
        created_at: session.created_at,
        last_used_at: session.last_used_at,
        current: session.id == current.id,
    });
    Ok(Json(sessions.collect()))
}

/// Sign out another browser
#[utoipa::path(delete, path = "/api/sessions/{session_id}", tag = "account",
    params(("session_id" = Uuid, Path)),
    responses((status = NO_CONTENT, description = "Signed out")))]
pub async fn end_session(
    State(tesseract): State<Tesseract>,
    SignedIn(current): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    tesseract.end_session(&current.user, SessionId(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}
