use std::io;
use std::time::{Duration, Instant};

use openidconnect::core::{CoreClient, CoreProviderMetadata, CoreResponseType};
use openidconnect::{
    AuthenticationFlow, AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointMaybeSet,
    EndpointNotSet, EndpointSet, HttpRequest, HttpResponse, IssuerUrl, Nonce, PkceCodeChallenge,
    PkceCodeVerifier, RedirectUrl, RequestTokenError, Scope, TokenResponse,
};
use tesseract_core::{Error, Token, User};
use tokio::sync::Mutex;
use tokio::task::spawn_blocking;
use ureq::Agent;
use url::Url;

use crate::WebAddress;
use crate::attempts::Attempts;
use crate::error::{ApiError, Result};

pub const CALLBACK: &str = "/api/sign-in/provider/callback";

const REQUEST_TIME_LIMIT: Duration = Duration::from_secs(8);
/// Providers change their keys now and then.
const METADATA_LIFETIME: Duration = Duration::from_secs(60 * 60);

/// An OpenID Connect provider, such as Google.
#[derive(Clone, Debug)]
pub struct ProviderSettings {
    name: String,
    issuer: IssuerUrl,
    client_id: ClientId,
    client_secret: ClientSecret,
}

impl ProviderSettings {
    pub fn new(
        name: String,
        issuer: String,
        client_id: String,
        client_secret: String,
    ) -> std::result::Result<Self, url::ParseError> {
        Ok(Self {
            name,
            issuer: IssuerUrl::new(issuer)?,
            client_id: ClientId::new(client_id),
            client_secret: ClientSecret::new(client_secret),
        })
    }
}

pub struct Provider {
    settings: ProviderSettings,
    callback: RedirectUrl,
    http: Agent,
    metadata: Mutex<Option<(Instant, CoreProviderMetadata)>>,
    attempts: Attempts<Attempt>,
}

/// What a person wants to do with their account at the provider.
pub enum Purpose {
    SignIn,
    Link { user: User, invitation: Option<Token> },
}

pub struct Attempt {
    pub purpose: Purpose,
    nonce: Nonce,
    verifier: PkceCodeVerifier,
}

/// An account that the provider vouches for.
pub struct Account {
    pub issuer: String,
    pub subject: String,
    pub name: String,
}

type Client = CoreClient<
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointMaybeSet,
    EndpointMaybeSet,
>;

impl Provider {
    pub fn new(settings: ProviderSettings, address: &WebAddress) -> Self {
        let mut callback = address.url().clone();
        callback.set_path(CALLBACK);
        let http = Agent::config_builder()
            .timeout_global(Some(REQUEST_TIME_LIMIT))
            .http_status_as_error(false)
            // The provider must not send us to other machines in the network.
            .max_redirects(0)
            .build()
            .new_agent();
        Self {
            settings,
            callback: RedirectUrl::from_url(callback),
            http,
            metadata: Mutex::default(),
            attempts: Attempts::default(),
        }
    }

    pub fn name(&self) -> &str {
        &self.settings.name
    }

    /// Returns the provider's page to open, and the secret that finishes the attempt.
    pub async fn start(&self, purpose: Purpose) -> Result<(Url, String)> {
        let client = self.client().await?;
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let nonce = Nonce::new_random();
        let attempt = Attempt { purpose, nonce: nonce.clone(), verifier };
        let secret = self.attempts.start(attempt);
        let state = CsrfToken::new(secret.clone());
        let flow = AuthenticationFlow::<CoreResponseType>::AuthorizationCode;
        let (url, _, _) = client
            .authorize_url(flow, || state, || nonce)
            .add_scope(Scope::new("email".to_owned()))
            .set_pkce_challenge(challenge)
            .url();
        Ok((url, secret))
    }

    pub fn attempt(&self, secret: &str) -> Option<Attempt> {
        self.attempts.finish(secret)
    }

    /// Exchanges the code from the provider for the account that belongs to it.
    pub async fn account(&self, code: String, attempt: &Attempt) -> Result<Account> {
        let client = self.client().await?;
        let response = client
            .exchange_code(AuthorizationCode::new(code))
            .map_err(internal)?
            .set_pkce_verifier(PkceCodeVerifier::new(attempt.verifier.secret().clone()))
            .request_async(&|request| send(self.http.clone(), request))
            .await
            .map_err(|error| match error {
                RequestTokenError::Request(_) => Error::unavailable(error).into(),
                error => internal(error),
            })?;
        let token = response.id_token().ok_or_else(|| {
            internal(io::Error::other("the provider did not say whose account it is"))
        })?;
        let claims = token.claims(&client.id_token_verifier(), &attempt.nonce).map_err(internal)?;
        let email = claims.email().map(|email| email.to_string());
        Ok(Account {
            issuer: claims.issuer().to_string(),
            subject: claims.subject().to_string(),
            name: email.unwrap_or_else(|| self.settings.name.clone()),
        })
    }

    async fn client(&self) -> Result<Client> {
        let mut cached = self.metadata.lock().await;
        let metadata = match &*cached {
            Some((fetched, metadata)) if fetched.elapsed() < METADATA_LIFETIME => metadata.clone(),
            _ => {
                let http = |request| send(self.http.clone(), request);
                let issuer = self.settings.issuer.clone();
                let metadata = CoreProviderMetadata::discover_async(issuer, &http)
                    .await
                    .map_err(Error::unavailable)?;
                *cached = Some((Instant::now(), metadata.clone()));
                metadata
            }
        };
        let ProviderSettings { client_id, client_secret, .. } = self.settings.clone();
        Ok(CoreClient::from_provider_metadata(metadata, client_id, Some(client_secret))
            .set_redirect_uri(self.callback.clone()))
    }
}

async fn send(
    agent: Agent,
    request: HttpRequest,
) -> std::result::Result<HttpResponse, ureq::Error> {
    spawn_blocking(move || {
        let (head, mut body) = agent.run(request)?.into_parts();
        Ok(HttpResponse::from_parts(head, body.read_to_vec()?))
    })
    .await
    .map_err(io::Error::other)?
}

fn internal(error: impl std::error::Error + Send + Sync + 'static) -> ApiError {
    ApiError::Internal(error.into())
}
