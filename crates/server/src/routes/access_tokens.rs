use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tesseract_core::{AccessTokenId, Tesseract};
use time::OffsetDateTime;
use url::Url;
use utoipa::ToSchema;
use uuid::Uuid;

use super::extract::{InWorkspace, Json as Body, Path, app_access};
use crate::error::Result;
use crate::session::SignedIn;

/// What an app can do besides searching
#[derive(Serialize, Deserialize, ToSchema)]
pub struct AppRights {
    /// Whether it can only search
    read_only: bool,
    /// Whether it can also change what notes and items say, unless it can only search
    #[serde(default)]
    can_change_texts: bool,
    /// They do not say where they were taken
    #[serde(default)]
    can_see_photos: bool,
    /// Whether it can also move notes and items to the trash, and restore deleted ones and earlier
    /// versions, unless it can only search
    #[serde(default)]
    can_delete_and_restore: bool,
    /// Whether it can also move notes and items to another workspace that it can use, unless it can
    /// only search
    #[serde(default)]
    can_move: bool,
}

impl From<AppRights> for tesseract_core::AppRights {
    fn from(rights: AppRights) -> Self {
        let AppRights {
            read_only,
            can_change_texts,
            can_see_photos,
            can_delete_and_restore,
            can_move,
        } = rights;
        Self { read_only, can_change_texts, can_see_photos, can_delete_and_restore, can_move }
    }
}

impl From<tesseract_core::AppRights> for AppRights {
    fn from(rights: tesseract_core::AppRights) -> Self {
        let tesseract_core::AppRights {
            read_only,
            can_change_texts,
            can_see_photos,
            can_delete_and_restore,
            can_move,
        } = rights;
        Self { read_only, can_change_texts, can_see_photos, can_delete_and_restore, can_move }
    }
}

#[derive(Deserialize, ToSchema)]
pub struct NewAccessToken {
    /// A new UUID, version 7. Repeating a request replaces the secret of the first one
    id: Uuid,
    /// To tell it apart from others, such as the app that uses it
    #[schema(max_length = 64)]
    name: String,
    #[serde(flatten)]
    rights: AppRights,
    /// Other workspaces that it can use as well
    #[serde(default)]
    other_workspace_ids: Vec<Uuid>,
}

/// Lets an AI app use workspaces
#[derive(Serialize, ToSchema)]
pub struct AccessToken {
    id: Uuid,
    name: String,
    /// Where it saves, unless it names another one
    workspace_name: String,
    other_workspace_names: Vec<String>,
    #[serde(flatten)]
    rights: AppRights,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    last_used_at: Option<OffsetDateTime>,
    /// The website of an app that asked for access by itself
    website: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct CreatedAccessToken {
    /// For the app. It cannot be read again
    secret: String,
}

impl From<tesseract_core::AccessToken> for AccessToken {
    fn from(token: tesseract_core::AccessToken) -> Self {
        let names = token.other_workspaces.into_iter().map(|workspace| workspace.name);
        Self {
            id: token.id.0,
            name: token.name,
            workspace_name: token.workspace.name,
            other_workspace_names: names.collect(),
            rights: token.rights.into(),
            created_at: token.created_at,
            last_used_at: token.last_used_at,
            website: token.app.and_then(|app| website(&app.client_id)),
        }
    }
}

fn website(client_id: &str) -> Option<String> {
    Url::parse(client_id).ok()?.host_str().map(str::to_owned)
}

/// List your access tokens, newest first
#[utoipa::path(get, path = "/api/access-tokens", tag = "access-tokens",
    responses((status = OK, body = Vec<AccessToken>)))]
pub async fn list(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
) -> Result<Json<Vec<AccessToken>>> {
    let tokens = tesseract.access_tokens(&session.user).await?;
    Ok(Json(tokens.into_iter().map(Into::into).collect()))
}

/// Create an access token
///
/// The workspace in the path is where the app saves, unless it names another one.
#[utoipa::path(post, path = "/api/workspaces/{workspace_id}/access-tokens",
    tag = "access-tokens",
    params(("workspace_id" = Uuid, Path)),
    request_body = NewAccessToken,
    responses((status = CREATED, body = CreatedAccessToken)))]
pub async fn create(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
    InWorkspace(access): InWorkspace,
    Body(NewAccessToken { id, name, rights, other_workspace_ids }): Body<NewAccessToken>,
) -> Result<(StatusCode, Json<CreatedAccessToken>)> {
    let access =
        app_access(&tesseract, &session.user, access, other_workspace_ids, rights.into()).await?;
    let id = AccessTokenId(id);
    let (token, _) = tesseract.create_access_token(&session.user, &access, id, &name).await?;
    Ok((StatusCode::CREATED, Json(CreatedAccessToken { secret: token.secret().to_owned() })))
}

/// Change what an app can do
///
/// Applies at once, so nobody has to connect the app again.
#[utoipa::path(put, path = "/api/access-tokens/{access_token_id}/rights", tag = "access-tokens",
    params(("access_token_id" = Uuid, Path)),
    request_body = AppRights,
    responses((status = NO_CONTENT, description = "Changed")))]
pub async fn set_rights(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
    Path(id): Path<Uuid>,
    Body(rights): Body<AppRights>,
) -> Result<StatusCode> {
    tesseract.set_app_rights(&session.user, AccessTokenId(id), rights.into()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Delete an access token
///
/// The app that uses it loses access at once.
#[utoipa::path(delete, path = "/api/access-tokens/{access_token_id}", tag = "access-tokens",
    params(("access_token_id" = Uuid, Path)),
    responses((status = NO_CONTENT, description = "Deleted")))]
pub async fn delete(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    tesseract.delete_access_token(&session.user, AccessTokenId(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}
