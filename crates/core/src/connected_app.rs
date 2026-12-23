//! Apps that sign in with OAuth, which replace their tokens again and again.

use time::{Duration, OffsetDateTime};

use crate::service::{now, valid_name};
use crate::{
    AccessToken, AccessTokenId, AppAccess, Error, Result, Tesseract, Token, TokenHash, User,
};

const ACCESS_LIFETIME: Duration = Duration::hours(1);
/// Counted from the last refresh.
const CONNECTION_LIFETIME: Duration = Duration::days(90);
/// Parts of an app may refresh at the same time, without knowing of each other.
const REFRESH_OVERLAP: Duration = Duration::minutes(1);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectedApp {
    /// The address where the app describes itself.
    pub client_id: String,
    pub expires_at: OffsetDateTime,
    pub refresh: TokenHash,
    /// Works until the app has shown that it received the tokens that followed.
    pub previous_refresh: Option<TokenHash>,
    /// The next tokens follow from this and the refresh token. A repeated refresh therefore gets
    /// the same ones, although only their hashes are stored.
    pub seed: [u8; 32],
    pub refreshed_at: OffsetDateTime,
}

#[derive(Clone, Debug)]
pub struct AppTokens {
    pub access: Token,
    pub refresh: Token,
    /// How long the access token works.
    pub lifetime: Duration,
}

impl AppTokens {
    fn new(access: Token, refresh: Token) -> Self {
        Self { access, refresh, lifetime: ACCESS_LIFETIME }
    }
}

impl Tesseract {
    /// Only call this once the user has agreed.
    pub async fn connect_app(
        &self,
        user: &User,
        access: &AppAccess,
        client_id: &str,
        name: &str,
        read_only: bool,
    ) -> Result<AppTokens> {
        let tokens = AppTokens::new(Token::generate(), Token::generate());
        let now = now();
        let access_token = AccessToken {
            id: AccessTokenId::generate(),
            name: valid_name(name)?,
            workspace: access.main().workspace().clone(),
            other_workspaces: access.others(),
            read_only,
            created_at: now,
            last_used_at: None,
            app: Some(ConnectedApp {
                client_id: client_id.to_owned(),
                expires_at: now + ACCESS_LIFETIME,
                refresh: tokens.refresh.hash(),
                previous_refresh: None,
                seed: rand::random(),
                refreshed_at: now,
            }),
        };
        self.storage.set_access_token(user.id, &tokens.access.hash(), &access_token).await?;
        Ok(tokens)
    }

    /// Replaces both tokens. An app that lost the answer can repeat this.
    pub async fn refresh_app(&self, client_id: &str, refresh: &Token) -> Result<AppTokens> {
        const REFUSED: Error = Error::NotFound("refresh token");
        let hash = refresh.hash();
        let (user, token) = self.storage.access_token_by_refresh(&hash).await?.ok_or(REFUSED)?;
        let app = token.app.filter(|app| app.client_id == client_id).ok_or(REFUSED)?;

        let now = now();
        let age = now - app.refreshed_at;
        let is_repeated = app.refresh != hash;
        let was_answered = token.last_used_at.is_some_and(|used| used >= app.refreshed_at);
        let is_stolen = is_repeated && was_answered && age > REFRESH_OVERLAP;
        if is_stolen || age > CONNECTION_LIFETIME {
            self.storage.delete_access_token(user, token.id).await?;
            return Err(REFUSED);
        }

        let next = |purpose| refresh.derive(&app.seed, purpose);
        let tokens = AppTokens::new(next("access"), next("refresh"));
        let refreshed = ConnectedApp {
            expires_at: now + ACCESS_LIFETIME,
            refresh: tokens.refresh.hash(),
            previous_refresh: Some(hash),
            refreshed_at: if is_repeated { app.refreshed_at } else { now },
            ..app
        };
        let access = tokens.access.hash();
        let is_current = self.storage.refresh_access_token(token.id, &access, &refreshed).await?;
        is_current.then_some(tokens).ok_or(REFUSED)
    }
}
