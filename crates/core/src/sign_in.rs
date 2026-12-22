//! Invitations, ways to sign in, and sessions.

use time::{Duration, OffsetDateTime};

use crate::service::{now, valid_name};
use crate::{Error, Result, SessionId, SignInId, Tesseract, Token, User};

const INVITATION_LIFETIME: Duration = Duration::days(3);
/// Counted from the last use.
const SESSION_LIFETIME: Duration = Duration::days(90);
/// Saves a write on every request.
const SESSION_UPDATE_INTERVAL: Duration = Duration::hours(1);
const MAX_USER_AGENT_CHARS: usize = 256;

/// Lets a user add their first way to sign in, or a new one after losing the others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invitation {
    pub user: User,
    pub expires_at: OffsetDateTime,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignIn {
    pub id: SignInId,
    pub method: SignInMethod,
    pub name: String,
    pub created_at: OffsetDateTime,
    pub last_used_at: Option<OffsetDateTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignInMethod {
    Passkey {
        credential_id: String,
        /// The public key and counter, in the format of the passkey library.
        credential: String,
    },
    /// An account at an OpenID Connect provider. The subject is its permanent id there.
    Account { issuer: String, subject: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub id: SessionId,
    pub user: User,
    /// What the browser says about itself.
    pub user_agent: Option<String>,
    pub created_at: OffsetDateTime,
    pub last_used_at: OffsetDateTime,
    pub expires_at: OffsetDateTime,
}

impl Tesseract {
    /// Replaces an earlier invitation of the same user.
    pub async fn invite(&self, user: &User) -> Result<(Token, Invitation)> {
        let token = Token::generate();
        let invitation = Invitation { user: user.clone(), expires_at: now() + INVITATION_LIFETIME };
        self.storage.set_invitation(&token.hash(), &invitation).await?;
        Ok((token, invitation))
    }

    pub async fn invitation(&self, token: &Token) -> Result<Invitation> {
        let invitation = self.storage.invitation(&token.hash(), now()).await?;
        invitation.ok_or(Error::NotFound("invitation"))
    }

    /// Uses up the invitation, if there is one.
    pub async fn add_sign_in(
        &self,
        user: &User,
        method: SignInMethod,
        name: &str,
        invitation: Option<&Token>,
    ) -> Result<SignIn> {
        let sign_in = SignIn {
            id: SignInId::generate(),
            method,
            name: valid_name(name)?,
            created_at: now(),
            last_used_at: None,
        };
        let invitation = invitation.map(Token::hash);
        self.storage.insert_sign_in(user.id, &sign_in, invitation.as_ref()).await?;
        Ok(sign_in)
    }

    pub async fn sign_ins(&self, user: &User) -> Result<Vec<SignIn>> {
        self.storage.sign_ins(user.id).await
    }

    pub async fn passkey(&self, credential_id: &str) -> Result<(User, SignIn)> {
        let found = self.storage.sign_in_by_passkey(credential_id).await?;
        found.ok_or(Error::NotFound("passkey"))
    }

    pub async fn account(&self, issuer: &str, subject: &str) -> Result<(User, SignIn)> {
        let found = self.storage.sign_in_by_account(issuer, subject).await?;
        found.ok_or(Error::NotFound("account"))
    }

    /// Keeps the last one, because without it the user could not come back.
    pub async fn remove_sign_in(&self, user: &User, id: SignInId) -> Result<()> {
        if self.storage.delete_sign_in_unless_last(user.id, id).await? {
            return Ok(());
        }
        if self.sign_ins(user).await?.iter().any(|sign_in| sign_in.id == id) {
            Err(Error::Invalid("the last way to sign in cannot be removed"))
        } else {
            Err(Error::NotFound("way to sign in"))
        }
    }

    /// Only call this once the user has proved who they are with this way to sign in.
    pub async fn start_session(
        &self,
        user: &User,
        sign_in: &SignIn,
        user_agent: Option<&str>,
    ) -> Result<Token> {
        let token = Token::generate();
        let now = now();
        let session = Session {
            id: SessionId::generate(),
            user: user.clone(),
            user_agent: user_agent.map(|text| text.chars().take(MAX_USER_AGENT_CHARS).collect()),
            created_at: now,
            last_used_at: now,
            expires_at: now + SESSION_LIFETIME,
        };
        self.storage.insert_session(&token.hash(), &session, sign_in).await?;
        Ok(token)
    }

    pub async fn session(&self, token: &Token) -> Result<Session> {
        let now = now();
        let session = self.storage.session(&token.hash(), now).await?;
        let mut session = session.ok_or(Error::NotFound("session"))?;
        if now - session.last_used_at > SESSION_UPDATE_INTERVAL {
            session.last_used_at = now;
            session.expires_at = now + SESSION_LIFETIME;
            self.storage.extend_session(&session).await?;
        }
        Ok(session)
    }

    /// Last used first.
    pub async fn sessions(&self, user: &User) -> Result<Vec<Session>> {
        self.storage.sessions(user, now()).await
    }

    pub async fn end_session(&self, user: &User, id: SessionId) -> Result<()> {
        let ended = self.storage.delete_session(user.id, id).await?;
        ended.then_some(()).ok_or(Error::NotFound("session"))
    }
}
