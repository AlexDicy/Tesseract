use axum::extract::State;
use axum::extract::rejection::{FormRejection, JsonRejection};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Form, Json};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::access_tokens::AppRights;
use super::extract::{InWorkspace, Json as Body, Query, app_access};
use crate::App;
use crate::error::Result;
use crate::oauth::{
    self, AuthorizationRequest, ClientMetadata, REGISTRATION, TOKEN, TokenError, TokenRequest,
};
use crate::session::SignedIn;

/// An app that asks for access
#[derive(Serialize, ToSchema)]
pub struct AskingApp {
    /// What the app calls itself. Always show the website next to it, because anyone can choose
    /// any name
    name: String,
    website: String,
    /// The host that gets the answer
    redirect_host: String,
    /// Whether the answer goes to a program on the person's computer, which could be any program
    is_local: bool,
    /// Tells the app that the person refused
    refuse_url: String,
}

#[derive(Deserialize, ToSchema)]
pub struct Permission {
    #[serde(flatten)]
    rights: AppRights,
    /// Other workspaces that it can use as well
    #[serde(default)]
    other_workspace_ids: Vec<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct Permitted {
    /// Send the person here, which brings them back to the app
    url: String,
}

#[derive(Serialize, ToSchema)]
pub struct Tokens {
    access_token: String,
    /// `Bearer`
    token_type: &'static str,
    /// In seconds
    expires_in: i64,
    /// Works once, and replaces both tokens
    refresh_token: String,
}

#[derive(Serialize, ToSchema)]
pub struct Registered {
    client_id: String,
    #[serde(flatten)]
    metadata: ClientMetadata,
    grant_types: [&'static str; 2],
    response_types: [&'static str; 1],
    /// `none`, whatever the app asked for
    token_endpoint_auth_method: &'static str,
}

/// In the format of OAuth
#[derive(Serialize, ToSchema)]
pub struct TokenFailure {
    /// `invalid_grant` if the person has to connect the app again
    error: &'static str,
}

/// Find out which app asks for access
///
/// The parameters are those that the app added to the address of the page.
#[utoipa::path(get, path = "/api/authorization", tag = "oauth",
    params(AuthorizationRequest),
    responses((status = OK, body = AskingApp)))]
pub async fn read(
    State(app): State<App>,
    SignedIn(_): SignedIn,
    Query(request): Query<AuthorizationRequest>,
) -> Result<Json<AskingApp>> {
    let client = app.oauth.client(&request).await?;
    Ok(Json(AskingApp {
        redirect_host: client.redirect.host_str().unwrap_or_default().to_owned(),
        is_local: client.is_local(),
        refuse_url: app.oauth.refuse(&request, &client).into(),
        name: client.name,
        website: client.website,
    }))
}

/// Let the app use workspaces
///
/// The one in the path is where the app saves, unless it names another one.
#[utoipa::path(post, path = "/api/workspaces/{workspace_id}/authorizations", tag = "oauth",
    params(("workspace_id" = Uuid, Path), AuthorizationRequest),
    request_body = Permission,
    responses((status = OK, body = Permitted)))]
pub async fn allow(
    State(app): State<App>,
    SignedIn(session): SignedIn,
    InWorkspace(access): InWorkspace,
    Query(request): Query<AuthorizationRequest>,
    Body(Permission { rights, other_workspace_ids }): Body<Permission>,
) -> Result<Json<Permitted>> {
    let access =
        app_access(&app.tesseract, &session.user, access, other_workspace_ids, rights.into())
            .await?;
    let client = app.oauth.client(&request).await?;
    let url = app.oauth.allow(request, client, session.user, access);
    Ok(Json(Permitted { url: url.into() }))
}

/// Register an app
///
/// Nothing is stored, because the id contains the description.
#[utoipa::path(post, path = REGISTRATION, tag = "oauth", security(()),
    request_body = ClientMetadata,
    responses((status = CREATED, body = Registered), (status = BAD_REQUEST, body = TokenFailure)))]
pub async fn register(
    request: std::result::Result<Json<ClientMetadata>, JsonRejection>,
) -> std::result::Result<(StatusCode, Json<Registered>), Response> {
    let Ok(Json(metadata)) = request else {
        return Err(failure("invalid_client_metadata"));
    };
    let client_id = oauth::register(&metadata).ok_or_else(|| failure("invalid_redirect_uri"))?;
    let registered = Registered {
        client_id,
        metadata,
        grant_types: ["authorization_code", "refresh_token"],
        response_types: ["code"],
        token_endpoint_auth_method: "none",
    };
    Ok((StatusCode::CREATED, Json(registered)))
}

/// Exchange a code or a refresh token for new tokens
#[utoipa::path(post, path = TOKEN, tag = "oauth", security(()),
    request_body(content = TokenRequest, content_type = "application/x-www-form-urlencoded"),
    responses((status = OK, body = Tokens), (status = BAD_REQUEST, body = TokenFailure)))]
pub async fn tokens(
    State(app): State<App>,
    request: std::result::Result<Form<TokenRequest>, FormRejection>,
) -> std::result::Result<Json<Tokens>, Response> {
    let Ok(Form(request)) = request else { return Err(failure("invalid_request")) };
    let tokens = app.oauth.tokens(&app.tesseract, request).await.map_err(|error| match error {
        TokenError::InvalidGrant => failure("invalid_grant"),
        TokenError::InvalidTarget => failure("invalid_target"),
        TokenError::Failed(error) => error.into_response(),
    })?;
    Ok(Json(Tokens {
        access_token: tokens.access.secret().to_owned(),
        token_type: "Bearer",
        expires_in: tokens.lifetime.whole_seconds(),
        refresh_token: tokens.refresh.secret().to_owned(),
    }))
}

fn failure(error: &'static str) -> Response {
    (StatusCode::BAD_REQUEST, Json(TokenFailure { error })).into_response()
}
