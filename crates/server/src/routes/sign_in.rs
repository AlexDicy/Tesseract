use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Redirect;
use axum_extra::extract::CookieJar;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tesseract_core::{Error, SignInMethod};
use utoipa::{IntoParams, ToSchema};

use super::account::User;
use super::extract::{Json as Body, Query};
use crate::App;
use crate::error::{ApiError, Result};
use crate::passkeys::PasskeyOptions;
use crate::provider::{Account, Attempt, Provider, Purpose};
use crate::session::{self, SignedIn, cookie_name, private_cookie};

const PROVIDER_COOKIE: &str = "provider-attempt";

/// How people can sign in here
#[derive(Serialize, ToSchema)]
pub struct SignInOptions {
    /// The name of the OpenID Connect provider, if one is set up. Passkeys always work
    provider: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct PasskeySignIn {
    /// From the first step
    attempt: String,
    /// The browser's answer, from `toJSON()`
    #[schema(value_type = Object)]
    credential: Value,
}

/// Where to continue
#[derive(Serialize, ToSchema)]
pub struct ProviderPage {
    /// Send the browser there
    url: String,
}

/// What the provider adds to the address when it sends the browser back
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ProviderAnswer {
    state: Option<String>,
    code: Option<String>,
}

/// How people can sign in here
#[utoipa::path(get, path = "/api/sign-in", tag = "sign-in", security(()),
    responses((status = OK, body = SignInOptions)))]
pub async fn options(State(app): State<App>) -> Json<SignInOptions> {
    let provider = app.provider.map(|provider| provider.name().to_owned());
    Json(SignInOptions { provider })
}

/// Sign in with a passkey, step 1
#[utoipa::path(post, path = "/api/sign-in/passkey/options", tag = "sign-in", security(()),
    responses((status = OK, body = PasskeyOptions)))]
pub async fn start_passkey(State(app): State<App>) -> Result<Json<PasskeyOptions>> {
    Ok(Json(app.passkeys.start_sign_in()?))
}

/// Sign in with a passkey, step 2
///
/// Sets the session cookie.
#[utoipa::path(post, path = "/api/sign-in/passkey", tag = "sign-in", security(()),
    request_body = PasskeySignIn,
    responses((status = OK, body = User)))]
pub async fn finish_passkey(
    State(app): State<App>,
    headers: HeaderMap,
    cookies: CookieJar,
    Body(PasskeySignIn { attempt, credential }): Body<PasskeySignIn>,
) -> Result<(CookieJar, Json<User>)> {
    let (user, sign_in) = app.passkeys.finish_sign_in(&app.tesseract, &attempt, credential).await?;
    let cookies = session::start(&app, &user, &sign_in, &headers, cookies).await?;
    Ok((cookies, Json(user.into())))
}

/// Sign in with the provider
#[utoipa::path(post, path = "/api/sign-in/provider", tag = "sign-in", security(()),
    responses((status = OK, body = ProviderPage)))]
pub async fn start_provider(
    State(app): State<App>,
    cookies: CookieJar,
) -> Result<(CookieJar, Json<ProviderPage>)> {
    open_provider(&app, cookies, Purpose::SignIn).await
}

pub async fn open_provider(
    app: &App,
    cookies: CookieJar,
    purpose: Purpose,
) -> Result<(CookieJar, Json<ProviderPage>)> {
    let provider = app.provider.as_ref().ok_or(ApiError::NotFound)?;
    let (url, secret) = provider.start(purpose).await?;
    // Only the browser that started can finish. Otherwise someone could link their own account
    // to the person who opens their address.
    let cookies = cookies.add(private_cookie(&app.address, PROVIDER_COOKIE, secret));
    Ok((cookies, Json(ProviderPage { url: url.into() })))
}

/// Where the provider sends the browser back to
///
/// Continues to a page, not to be called by one. See api.md for the pages.
#[utoipa::path(get, path = crate::provider::CALLBACK, tag = "sign-in", security(()),
    params(ProviderAnswer),
    responses((status = SEE_OTHER, description = "Continues to a page")))]
pub async fn finish_provider(
    State(app): State<App>,
    headers: HeaderMap,
    cookies: CookieJar,
    Query(ProviderAnswer { state, code }): Query<ProviderAnswer>,
) -> Result<(CookieJar, Redirect)> {
    let provider = app.provider.clone().ok_or(ApiError::NotFound)?;
    let started = cookies
        .get(&cookie_name(&app.address, PROVIDER_COOKIE))
        .map(|cookie| cookie.value().to_owned());
    let cookies = cookies.remove(private_cookie(&app.address, PROVIDER_COOKIE, String::new()));

    let same_browser = state.filter(|state| started.as_ref() == Some(state));
    let Some(attempt) = same_browser.and_then(|state| provider.attempt(&state)) else {
        return Ok((cookies, Redirect::to("/sign-in?error=attempt_expired")));
    };
    let (on_success, on_failure) = match &attempt.purpose {
        Purpose::SignIn => ("/", "/sign-in"),
        Purpose::Link { invitation: Some(_), .. } => ("/", "/welcome"),
        Purpose::Link { invitation: None, .. } => ("/settings", "/settings"),
    };
    let Some(code) = code else {
        return Ok((cookies, Redirect::to(&format!("{on_failure}?error=cancelled"))));
    };
    match use_account(&app, &provider, attempt, code, &headers, cookies.clone()).await {
        Ok(cookies) => Ok((cookies, Redirect::to(on_success))),
        Err(error) => {
            error.log();
            let reason = match error {
                ApiError::Core(Error::NotFound("account")) => "not_linked",
                ApiError::Core(Error::NotFound("invitation")) => "invitation_expired",
                ApiError::Core(Error::AlreadyExists(_)) => "already_linked",
                _ => "failed",
            };
            Ok((cookies, Redirect::to(&format!("{on_failure}?error={reason}"))))
        }
    }
}

async fn use_account(
    app: &App,
    provider: &Provider,
    attempt: Attempt,
    code: String,
    headers: &HeaderMap,
    cookies: CookieJar,
) -> Result<CookieJar> {
    let account = provider.account(code, &attempt).await?;
    match attempt.purpose {
        Purpose::SignIn => {
            let (user, sign_in) = app.tesseract.account(&account.issuer, &account.subject).await?;
            session::start(app, &user, &sign_in, headers, cookies).await
        }
        Purpose::Link { user, invitation } => {
            let Account { issuer, subject, name } = account;
            let method = SignInMethod::Account { issuer, subject };
            let sign_in =
                app.tesseract.add_sign_in(&user, method, &name, invitation.as_ref()).await?;
            if invitation.is_some() {
                session::start(app, &user, &sign_in, headers, cookies).await
            } else {
                Ok(cookies)
            }
        }
    }
}

/// Sign out
///
/// Also succeeds without a session.
#[utoipa::path(post, path = "/api/sign-out", tag = "sign-in", security(()),
    responses((status = NO_CONTENT, description = "Signed out")))]
pub async fn sign_out(
    State(app): State<App>,
    signed_in: Option<SignedIn>,
    cookies: CookieJar,
) -> Result<(CookieJar, StatusCode)> {
    if let Some(SignedIn(session)) = signed_in {
        app.tesseract.end_session(&session.user, session.id).await?;
    }
    Ok((session::forget(&app, cookies), StatusCode::NO_CONTENT))
}
