use axum::extract::{FromRef, FromRequestParts, OptionalFromRequestParts};
use axum::http::HeaderMap;
use axum::http::header::USER_AGENT;
use axum::http::request::Parts;
use axum_extra::extract::CookieJar;
use axum_extra::extract::cookie::{Cookie, SameSite};
use tesseract_core::{Error, Session, SignIn, Token, User};
use time::Duration;

use crate::error::{ApiError, Result};
use crate::{App, WebAddress};

const SESSION: &str = "session";
/// Browsers do not keep a cookie for longer. The server decides when a session expires.
const COOKIE_LIFETIME: Duration = Duration::days(400);

/// Requires a session.
pub struct SignedIn(pub Session);

impl<S> FromRequestParts<S> for SignedIn
where
    App: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self> {
        let session = <Self as OptionalFromRequestParts<S>>::from_request_parts(parts, state);
        session.await?.ok_or(ApiError::NotSignedIn)
    }
}

impl<S> OptionalFromRequestParts<S> for SignedIn
where
    App: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Option<Self>> {
        let app = App::from_ref(state);
        let cookies = CookieJar::from_headers(&parts.headers);
        let Some(cookie) = cookies.get(&cookie_name(&app.address, SESSION)) else {
            return Ok(None);
        };
        match app.tesseract.session(&Token::from(cookie.value().to_owned())).await {
            Ok(session) => Ok(Some(Self(session))),
            Err(Error::NotFound(_)) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
}

/// Requires the session of an administrator.
pub struct Administrator;

impl<S> FromRequestParts<S> for Administrator
where
    App: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self> {
        let SignedIn(session) =
            <SignedIn as FromRequestParts<S>>::from_request_parts(parts, state).await?;
        let allowed = App::from_ref(state).tesseract.is_administrator(&session.user).await?;
        allowed.then_some(Self).ok_or(Error::NotAllowed.into())
    }
}

/// Only call this once the user has proved who they are with this way to sign in.
pub async fn start(
    app: &App,
    user: &User,
    sign_in: &SignIn,
    headers: &HeaderMap,
    cookies: CookieJar,
) -> Result<CookieJar> {
    let user_agent = headers.get(USER_AGENT).and_then(|value| value.to_str().ok());
    let token = app.tesseract.start_session(user, sign_in, user_agent).await?;
    let mut cookie = private_cookie(&app.address, SESSION, token.secret().to_owned());
    cookie.set_max_age(COOKIE_LIFETIME);
    Ok(cookies.add(cookie))
}

pub fn forget(app: &App, cookies: CookieJar) -> CookieJar {
    cookies.remove(private_cookie(&app.address, SESSION, String::new()))
}

/// Not readable by scripts, and not sent with requests that other websites make in the
/// background.
pub fn private_cookie(address: &WebAddress, name: &str, value: String) -> Cookie<'static> {
    Cookie::build((cookie_name(address, name), value))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(address.is_https())
        .build()
}

/// With this prefix, browsers make sure that no other subdomain can set the cookie.
pub fn cookie_name(address: &WebAddress, name: &str) -> String {
    if address.is_https() { format!("__Host-{name}") } else { name.to_owned() }
}
