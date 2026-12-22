use async_trait::async_trait;
use sqlx::{FromRow, Row as _};
use tesseract_core::{
    Error, Invitation, Result, Session, SessionId, SignIn, SignInId, SignInMethod, SignInStorage,
    TokenHash, User, UserId,
};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{Row, Store, failure};

const PASSKEY: &str = "passkey";

#[async_trait]
impl SignInStorage for Store {
    async fn set_invitation(&self, token: &TokenHash, invitation: &Invitation) -> Result<()> {
        sqlx::query(
            "INSERT INTO invitations (user_id, token_hash, expires_at) VALUES ($1, $2, $3)
             ON CONFLICT (user_id) DO UPDATE
             SET token_hash = excluded.token_hash, expires_at = excluded.expires_at",
        )
        .bind(invitation.user.id.0)
        .bind(&token.0[..])
        .bind(invitation.expires_at)
        .execute(&self.pool)
        .await
        .map_err(failure)?;
        Ok(())
    }

    async fn invitation(
        &self,
        token: &TokenHash,
        now: OffsetDateTime,
    ) -> Result<Option<Invitation>> {
        let row: Option<(Uuid, String, OffsetDateTime)> = sqlx::query_as(
            "SELECT users.id, users.name, invitations.expires_at
             FROM invitations JOIN users ON users.id = invitations.user_id
             WHERE invitations.token_hash = $1 AND invitations.expires_at > $2",
        )
        .bind(&token.0[..])
        .bind(now)
        .fetch_optional(&self.pool)
        .await
        .map_err(failure)?;
        Ok(row.map(|(id, name, expires_at)| {
            let user = User { id: UserId(id), name };
            Invitation { user, expires_at }
        }))
    }

    async fn insert_sign_in(
        &self,
        user: UserId,
        sign_in: &SignIn,
        invitation: Option<&TokenHash>,
    ) -> Result<()> {
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        if let Some(token) = invitation {
            let result = sqlx::query(
                "DELETE FROM invitations
                 WHERE user_id = $1 AND token_hash = $2 AND expires_at > $3",
            )
            .bind(user.0)
            .bind(&token.0[..])
            .bind(sign_in.created_at)
            .execute(&mut *transaction)
            .await
            .map_err(failure)?;
            if result.rows_affected() == 0 {
                return Err(Error::NotFound("invitation"));
            }
        }
        let (issuer, subject, credential) = match &sign_in.method {
            SignInMethod::Passkey { credential_id, credential } => {
                (PASSKEY, credential_id, Some(credential))
            }
            SignInMethod::Account { issuer, subject } => (issuer.as_str(), subject, None),
        };
        sqlx::query(
            "INSERT INTO sign_ins (id, user_id, issuer, subject, credential, name, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(sign_in.id.0)
        .bind(user.0)
        .bind(issuer)
        .bind(subject)
        .bind(credential)
        .bind(&sign_in.name)
        .bind(sign_in.created_at)
        .execute(&mut *transaction)
        .await
        .map_err(|error| match error.as_database_error() {
            Some(cause) if cause.is_unique_violation() => Error::AlreadyExists("way to sign in"),
            _ => failure(error),
        })?;
        transaction.commit().await.map_err(failure)
    }

    async fn sign_ins(&self, user: UserId) -> Result<Vec<SignIn>> {
        let rows: Vec<SignInRow> =
            sqlx::query_as("SELECT * FROM sign_ins WHERE user_id = $1 ORDER BY created_at, id")
                .bind(user.0)
                .fetch_all(&self.pool)
                .await
                .map_err(failure)?;
        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    async fn sign_in_by_passkey(&self, credential_id: &str) -> Result<Option<(User, SignIn)>> {
        self.sign_in_by_account(PASSKEY, credential_id).await
    }

    async fn sign_in_by_account(
        &self,
        issuer: &str,
        subject: &str,
    ) -> Result<Option<(User, SignIn)>> {
        let row: Option<UserSignInRow> = sqlx::query_as(
            "SELECT sign_ins.*, users.name AS user_name
             FROM sign_ins JOIN users ON users.id = sign_ins.user_id
             WHERE issuer = $1 AND subject = $2",
        )
        .bind(issuer)
        .bind(subject)
        .fetch_optional(&self.pool)
        .await
        .map_err(failure)?;
        Ok(row.map(|UserSignInRow(user, sign_in)| (user, sign_in)))
    }

    async fn delete_sign_in_unless_last(&self, user: UserId, id: SignInId) -> Result<bool> {
        let result = sqlx::query(
            "DELETE FROM sign_ins WHERE id = $1 AND user_id = $2
             AND (SELECT count(*) FROM sign_ins WHERE user_id = $2) > 1",
        )
        .bind(id.0)
        .bind(user.0)
        .execute(&self.pool)
        .await
        .map_err(failure)?;
        Ok(result.rows_affected() > 0)
    }

    async fn insert_session(
        &self,
        token: &TokenHash,
        session: &Session,
        sign_in: &SignIn,
    ) -> Result<()> {
        let credential = match &sign_in.method {
            SignInMethod::Passkey { credential, .. } => Some(credential),
            SignInMethod::Account { .. } => None,
        };
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        let result = sqlx::query(
            "UPDATE sign_ins SET credential = $1, last_used_at = $2 WHERE id = $3 AND user_id = $4",
        )
        .bind(credential)
        .bind(session.created_at)
        .bind(sign_in.id.0)
        .bind(session.user.id.0)
        .execute(&mut *transaction)
        .await
        .map_err(failure)?;
        if result.rows_affected() == 0 {
            return Err(Error::NotFound("way to sign in"));
        }
        sqlx::query("DELETE FROM sessions WHERE expires_at <= $1")
            .bind(session.created_at)
            .execute(&mut *transaction)
            .await
            .map_err(failure)?;
        sqlx::query(
            "INSERT INTO sessions
             (id, token_hash, user_id, sign_in_id, user_agent, created_at, last_used_at, expires_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(session.id.0)
        .bind(&token.0[..])
        .bind(session.user.id.0)
        .bind(sign_in.id.0)
        .bind(&session.user_agent)
        .bind(session.created_at)
        .bind(session.last_used_at)
        .bind(session.expires_at)
        .execute(&mut *transaction)
        .await
        .map_err(failure)?;
        transaction.commit().await.map_err(failure)
    }

    async fn session(&self, token: &TokenHash, now: OffsetDateTime) -> Result<Option<Session>> {
        let row: Option<SessionRow> = sqlx::query_as(
            "SELECT sessions.*, users.name AS user_name
             FROM sessions JOIN users ON users.id = sessions.user_id
             WHERE token_hash = $1 AND expires_at > $2",
        )
        .bind(&token.0[..])
        .bind(now)
        .fetch_optional(&self.pool)
        .await
        .map_err(failure)?;
        Ok(row.map(|row| row.0))
    }

    async fn sessions(&self, user: &User, now: OffsetDateTime) -> Result<Vec<Session>> {
        let rows: Vec<SessionRow> = sqlx::query_as(
            "SELECT sessions.*, users.name AS user_name
             FROM sessions JOIN users ON users.id = sessions.user_id
             WHERE user_id = $1 AND expires_at > $2
             ORDER BY last_used_at DESC, sessions.id DESC",
        )
        .bind(user.id.0)
        .bind(now)
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?;
        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    async fn extend_session(&self, session: &Session) -> Result<()> {
        sqlx::query("UPDATE sessions SET last_used_at = $1, expires_at = $2 WHERE id = $3")
            .bind(session.last_used_at)
            .bind(session.expires_at)
            .bind(session.id.0)
            .execute(&self.pool)
            .await
            .map_err(failure)?;
        Ok(())
    }

    async fn delete_session(&self, user: UserId, id: SessionId) -> Result<bool> {
        let result = sqlx::query("DELETE FROM sessions WHERE id = $1 AND user_id = $2")
            .bind(id.0)
            .bind(user.0)
            .execute(&self.pool)
            .await
            .map_err(failure)?;
        Ok(result.rows_affected() > 0)
    }
}

struct SignInRow(SignIn);

impl FromRow<'_, Row> for SignInRow {
    fn from_row(row: &Row) -> sqlx::Result<Self> {
        let subject = row.try_get("subject")?;
        let method = match row.try_get("credential")? {
            Some(credential) => SignInMethod::Passkey { credential_id: subject, credential },
            None => SignInMethod::Account { issuer: row.try_get("issuer")?, subject },
        };
        Ok(Self(SignIn {
            id: SignInId(row.try_get("id")?),
            method,
            name: row.try_get("name")?,
            created_at: row.try_get("created_at")?,
            last_used_at: row.try_get("last_used_at")?,
        }))
    }
}

struct UserSignInRow(User, SignIn);

impl FromRow<'_, Row> for UserSignInRow {
    fn from_row(row: &Row) -> sqlx::Result<Self> {
        Ok(Self(user(row)?, SignInRow::from_row(row)?.0))
    }
}

struct SessionRow(Session);

impl FromRow<'_, Row> for SessionRow {
    fn from_row(row: &Row) -> sqlx::Result<Self> {
        Ok(Self(Session {
            id: SessionId(row.try_get("id")?),
            user: user(row)?,
            user_agent: row.try_get("user_agent")?,
            created_at: row.try_get("created_at")?,
            last_used_at: row.try_get("last_used_at")?,
            expires_at: row.try_get("expires_at")?,
        }))
    }
}

/// From a row that has the user's id and name next to its own columns.
fn user(row: &Row) -> sqlx::Result<User> {
    Ok(User { id: UserId(row.try_get("user_id")?), name: row.try_get("user_name")? })
}
