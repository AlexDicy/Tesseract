//! Lets AI apps ask a person for access, the way MCP describes it.

mod clients;

use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tesseract_core::{AppAccess, AppTokens, Error, Tesseract, Token, User};
use url::Url;
use utoipa::{IntoParams, ToSchema};

use crate::attempts::Attempts;
use crate::error::{ApiError, Result};
use crate::{WebAddress, mcp};

use clients::Clients;
pub use clients::{Client, ClientMetadata, register};

/// Where the web page asks the person.
const PAGE: &str = "/authorize";
pub const TOKEN: &str = "/api/token";
pub const REGISTRATION: &str = "/api/registration";
pub const SERVER_METADATA: &str = "/.well-known/oauth-authorization-server";
pub const RESOURCE_METADATA: &str = "/.well-known/oauth-protected-resource/mcp";

const PKCE_METHOD: &str = "S256";

/// What an app adds to the address of the page
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AuthorizationRequest {
    /// `code`
    response_type: String,
    /// The https address where the app describes itself, or the id from its registration
    client_id: String,
    /// Where the app wants the answer
    redirect_uri: String,
    code_challenge: String,
    /// `S256`
    code_challenge_method: String,
    /// The address of the MCP server
    resource: Option<String>,
    /// The app gets it back
    state: Option<String>,
}

#[derive(Deserialize, ToSchema)]
#[serde(tag = "grant_type", rename_all = "snake_case")]
pub enum TokenRequest {
    AuthorizationCode {
        client_id: String,
        code: String,
        code_verifier: String,
        redirect_uri: Option<String>,
        resource: Option<String>,
    },
    RefreshToken {
        client_id: String,
        refresh_token: String,
        resource: Option<String>,
    },
}

pub enum TokenError {
    /// The person has to connect the app again.
    InvalidGrant,
    InvalidTarget,
    Failed(ApiError),
}

impl From<Error> for TokenError {
    fn from(error: Error) -> Self {
        match error {
            Error::NotFound(_) => Self::InvalidGrant,
            error => Self::Failed(error.into()),
        }
    }
}

pub struct OAuth {
    issuer: String,
    resource: Url,
    clients: Clients,
    grants: Attempts<Grant>,
}

/// What a person agreed to, until the app exchanges its code for tokens.
struct Grant {
    user: User,
    access: AppAccess,
    client: Client,
    redirect_uri: String,
    code_challenge: String,
}

impl OAuth {
    pub fn new(address: &WebAddress) -> Self {
        let mut resource = address.url().clone();
        resource.set_path(mcp::PATH);
        Self {
            issuer: address.origin().to_owned(),
            resource,
            // Only someone who tries out Tesseract on their own computer uses http.
            clients: Clients::new(!address.is_https()),
            grants: Attempts::default(),
        }
    }

    pub fn resource_metadata_address(&self) -> String {
        format!("{}{RESOURCE_METADATA}", self.issuer)
    }

    pub fn resource_metadata(&self) -> Value {
        json!({
            "resource": self.resource,
            "resource_name": "Tesseract",
            "authorization_servers": [self.issuer],
            "bearer_methods_supported": ["header"],
        })
    }

    pub fn server_metadata(&self) -> Value {
        json!({
            "issuer": self.issuer,
            "authorization_endpoint": format!("{}{PAGE}", self.issuer),
            "token_endpoint": format!("{}{TOKEN}", self.issuer),
            "registration_endpoint": format!("{}{REGISTRATION}", self.issuer),
            "response_types_supported": ["code"],
            "grant_types_supported": ["authorization_code", "refresh_token"],
            "code_challenge_methods_supported": [PKCE_METHOD],
            "token_endpoint_auth_methods_supported": ["none"],
            "client_id_metadata_document_supported": true,
            "authorization_response_iss_parameter_supported": true,
        })
    }

    /// Finds out who is asking. The person must see this before they decide.
    pub async fn client(&self, request: &AuthorizationRequest) -> Result<Client> {
        let is_supported = request.response_type == "code"
            && request.code_challenge_method == PKCE_METHOD
            && !request.code_challenge.is_empty()
            && self.is_for_us(request.resource.as_deref());
        if !is_supported {
            let reason = "the app asks for something that Tesseract does not support";
            return Err(ApiError::InvalidRequest(reason.to_owned()));
        }
        self.clients.find(&request.client_id, &request.redirect_uri).await
    }

    /// Returns the address that brings the person back to the app with a code.
    pub fn allow(
        &self,
        request: AuthorizationRequest,
        client: Client,
        user: User,
        access: AppAccess,
    ) -> Url {
        let AuthorizationRequest { redirect_uri, code_challenge, state, .. } = request;
        let redirect = client.redirect.clone();
        let grant = Grant { user, access, client, redirect_uri, code_challenge };
        let code = self.grants.start(grant);
        self.answer(redirect, state.as_deref(), "code", &code)
    }

    pub fn refuse(&self, request: &AuthorizationRequest, client: &Client) -> Url {
        self.answer(client.redirect.clone(), request.state.as_deref(), "error", "access_denied")
    }

    fn answer(&self, mut redirect: Url, state: Option<&str>, name: &str, value: &str) -> Url {
        redirect
            .query_pairs_mut()
            .append_pair(name, value)
            .extend_pairs(state.map(|state| ("state", state)))
            .append_pair("iss", &self.issuer);
        redirect
    }

    pub async fn tokens(
        &self,
        tesseract: &Tesseract,
        request: TokenRequest,
    ) -> std::result::Result<AppTokens, TokenError> {
        let (TokenRequest::AuthorizationCode { resource, .. }
        | TokenRequest::RefreshToken { resource, .. }) = &request;
        if !self.is_for_us(resource.as_deref()) {
            return Err(TokenError::InvalidTarget);
        }
        match request {
            TokenRequest::AuthorizationCode {
                client_id,
                code,
                code_verifier,
                redirect_uri,
                ..
            } => {
                let grant = self.grants.finish(&code).ok_or(TokenError::InvalidGrant)?;
                let challenge = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(code_verifier));
                let is_same_app = grant.client.id == client_id
                    && grant.code_challenge == challenge
                    && redirect_uri.is_none_or(|uri| uri == grant.redirect_uri);
                if !is_same_app {
                    return Err(TokenError::InvalidGrant);
                }
                let Grant { user, access, client, .. } = grant;
                Ok(tesseract.connect_app(&user, &access, &client.id, &client.name).await?)
            }
            TokenRequest::RefreshToken { client_id, refresh_token, .. } => {
                Ok(tesseract.refresh_app(&client_id, &Token::from(refresh_token)).await?)
            }
        }
    }

    /// Older apps do not say which server they want the tokens for.
    fn is_for_us(&self, resource: Option<&str>) -> bool {
        resource.is_none_or(|resource| Url::parse(resource).as_ref() == Ok(&self.resource))
    }
}
