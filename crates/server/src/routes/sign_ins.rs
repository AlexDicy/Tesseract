use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum_extra::extract::CookieJar;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tesseract_core::{SignInId, SignInMethod, Tesseract, Token, User};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::extract::{Json as Body, Path};
use super::sign_in::{ProviderPage, open_provider};
use crate::App;
use crate::error::{ApiError, Result};
use crate::passkeys::PasskeyOptions;
use crate::provider::Purpose;
use crate::session::{self, SignedIn};

#[derive(Deserialize, ToSchema)]
pub struct InvitationToken {
    /// The part of the invitation link after the `#`
    token: String,
}

#[derive(Serialize, ToSchema)]
pub struct Invitation {
    user_name: String,
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

/// Who adds a way to sign in
#[derive(Deserialize, ToSchema)]
pub struct AddSignIn {
    /// The token of an invitation. Not needed with a session
    invitation: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct NewPasskey {
    /// From the first step
    attempt: String,
    /// The browser's answer, from `toJSON()`
    #[schema(value_type = Object)]
    credential: Value,
    /// To tell it apart from others, such as "Phone"
    #[schema(max_length = 64)]
    name: String,
}

/// A way to sign in
#[derive(Serialize, ToSchema)]
pub struct SignIn {
    id: Uuid,
    kind: SignInKind,
    /// Chosen by the user for a passkey. Usually the email address for a provider account
    name: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    last_used_at: Option<OffsetDateTime>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SignInKind {
    Passkey,
    Provider,
}

impl From<tesseract_core::SignIn> for SignIn {
    fn from(sign_in: tesseract_core::SignIn) -> Self {
        Self {
            id: sign_in.id.0,
            kind: match sign_in.method {
                SignInMethod::Passkey { .. } => SignInKind::Passkey,
                SignInMethod::Account { .. } => SignInKind::Provider,
            },
            name: sign_in.name,
            created_at: sign_in.created_at,
            last_used_at: sign_in.last_used_at,
        }
    }
}

/// Look up an invitation
///
/// Does not use it up. Adding a way to sign in does.
#[utoipa::path(post, path = "/api/invitation", tag = "sign-in", security(()),
    request_body = InvitationToken,
    responses((status = OK, body = Invitation)))]
pub async fn invitation(
    State(tesseract): State<Tesseract>,
    Body(InvitationToken { token }): Body<InvitationToken>,
) -> Result<Json<Invitation>> {
    let invitation = tesseract.invitation(&Token::from(token)).await?;
    let tesseract_core::Invitation { user, expires_at } = invitation;
    Ok(Json(Invitation { user_name: user.name, expires_at }))
}

/// List your ways to sign in, oldest first
#[utoipa::path(get, path = "/api/sign-ins", tag = "account",
    responses((status = OK, body = Vec<SignIn>)))]
pub async fn list(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
) -> Result<Json<Vec<SignIn>>> {
    let sign_ins = tesseract.sign_ins(&session.user).await?;
    Ok(Json(sign_ins.into_iter().map(Into::into).collect()))
}

/// Add a passkey, step 1
///
/// Needs a session or an invitation.
#[utoipa::path(post, path = "/api/sign-ins/passkey/options", tag = "account",
    request_body = AddSignIn,
    responses((status = OK, body = PasskeyOptions)))]
pub async fn start_passkey(
    State(app): State<App>,
    signed_in: Option<SignedIn>,
    Body(AddSignIn { invitation }): Body<AddSignIn>,
) -> Result<Json<PasskeyOptions>> {
    let (user, invitation) = who(&app, signed_in, invitation).await?;
    Ok(Json(app.passkeys.start_registration(&app.tesseract, user, invitation).await?))
}

/// Add a passkey, step 2
///
/// With an invitation, this also sets the session cookie.
#[utoipa::path(post, path = "/api/sign-ins/passkey", tag = "account",
    request_body = NewPasskey,
    responses((status = CREATED, body = SignIn)))]
pub async fn add_passkey(
    State(app): State<App>,
    signed_in: Option<SignedIn>,
    headers: HeaderMap,
    mut cookies: CookieJar,
    Body(NewPasskey { attempt, credential, name }): Body<NewPasskey>,
) -> Result<(StatusCode, CookieJar, Json<SignIn>)> {
    let (user, sign_in) =
        app.passkeys.finish_registration(&app.tesseract, &attempt, credential, &name).await?;
    if signed_in.is_none_or(|SignedIn(session)| session.user != user) {
        cookies = session::start(&app, &user, &sign_in, &headers, cookies).await?;
    }
    Ok((StatusCode::CREATED, cookies, Json(sign_in.into())))
}

/// Link an account at the provider
///
/// Needs a session or an invitation. With an invitation, this also signs in.
#[utoipa::path(post, path = "/api/sign-ins/provider", tag = "account",
    request_body = AddSignIn,
    responses((status = OK, body = ProviderPage)))]
pub async fn start_provider(
    State(app): State<App>,
    signed_in: Option<SignedIn>,
    cookies: CookieJar,
    Body(AddSignIn { invitation }): Body<AddSignIn>,
) -> Result<(CookieJar, Json<ProviderPage>)> {
    let (user, invitation) = who(&app, signed_in, invitation).await?;
    open_provider(&app, cookies, Purpose::Link { user, invitation }).await
}

/// Remove a way to sign in
///
/// Also ends the sessions that were started with it. The last one cannot be removed.
#[utoipa::path(delete, path = "/api/sign-ins/{sign_in_id}", tag = "account",
    params(("sign_in_id" = Uuid, Path)),
    responses((status = NO_CONTENT, description = "Removed")))]
pub async fn remove(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    tesseract.remove_sign_in(&session.user, SignInId(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The invitation comes first: someone else may still be signed in on a shared computer.
async fn who(
    app: &App,
    signed_in: Option<SignedIn>,
    invitation: Option<String>,
) -> Result<(User, Option<Token>)> {
    if let Some(token) = invitation.map(Token::from) {
        let invitation = app.tesseract.invitation(&token).await?;
        return Ok((invitation.user, Some(token)));
    }
    let SignedIn(session) = signed_in.ok_or(ApiError::NotSignedIn)?;
    Ok((session.user, None))
}
