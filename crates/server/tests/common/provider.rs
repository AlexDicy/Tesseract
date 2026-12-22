//! A stand-in for an OpenID Connect provider.

use axum::routing::{get, post};
use axum::{Form, Json, Router};
use openidconnect::core::{CoreHmacKey, CoreIdToken, CoreIdTokenClaims, CoreJwsSigningAlgorithm};
use openidconnect::{PkceCodeChallenge, PkceCodeVerifier};
use serde::Deserialize;
use serde_json::{Value, json};
use tesseract_server::ProviderSettings;
use time::OffsetDateTime;
use tokio::net::TcpListener;
use url::Url;

const CLIENT_ID: &str = "tesseract";
const CLIENT_SECRET: &str = "for tests only";

#[derive(Deserialize)]
struct TokenRequest {
    code: String,
    code_verifier: String,
}

pub async fn start() -> ProviderSettings {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let issuer = format!("http://{}", listener.local_addr().unwrap());
    let description = json!({
        "issuer": issuer,
        "authorization_endpoint": format!("{issuer}/authorize"),
        "token_endpoint": format!("{issuer}/token"),
        "jwks_uri": format!("{issuer}/keys"),
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["HS256"],
    });
    let token_issuer = issuer.clone();
    let server = Router::new()
        .route("/.well-known/openid-configuration", get(async || Json(description)))
        .route("/keys", get(async || Json(json!({ "keys": [] }))))
        .route("/token", post(async |Form(request)| Json(token(token_issuer, request))));
    tokio::spawn(async { axum::serve(listener, server).await.unwrap() });
    let [name, id, secret] = ["Example", CLIENT_ID, CLIENT_SECRET].map(str::to_owned);
    ProviderSettings::new(name, issuer, id, secret).unwrap()
}

/// What the provider answers after a person agrees to sign in on the given page.
pub fn callback(page: &str, subject: &str) -> String {
    let page = Url::parse(page).unwrap();
    let parameter = |name| page.query_pairs().find(|(key, _)| key == name).unwrap().1.into_owned();
    let redirect = Url::parse(&parameter("redirect_uri")).unwrap();
    // Carries what a real provider would remember.
    let code = [subject, &parameter("nonce"), &parameter("code_challenge")].join(".");
    format!("{}?state={}&code={code}", redirect.path(), parameter("state"))
}

fn token(issuer: String, TokenRequest { code, code_verifier }: TokenRequest) -> Value {
    let [subject, nonce, challenge] = code.split('.').collect::<Vec<_>>().try_into().unwrap();
    let verifier = PkceCodeVerifier::new(code_verifier);
    assert_eq!(PkceCodeChallenge::from_code_verifier_sha256(&verifier).as_str(), challenge);

    let now = OffsetDateTime::now_utc().unix_timestamp();
    let claims: CoreIdTokenClaims = serde_json::from_value(json!({
        "iss": issuer,
        "aud": CLIENT_ID,
        "sub": subject,
        "email": format!("{subject}@mail.example"),
        "nonce": nonce,
        "iat": now,
        "exp": now + 60,
    }))
    .unwrap();
    let key = CoreHmacKey::new(CLIENT_SECRET);
    let token = CoreIdToken::new(claims, &key, CoreJwsSigningAlgorithm::HmacSha256, None, None);
    json!({ "access_token": "unused", "token_type": "Bearer", "id_token": token.unwrap() })
}
