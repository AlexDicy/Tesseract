use async_trait::async_trait;
use sqlx::{FromRow, Row as _};
use tesseract_core::{
    AccessToken, AccessTokenId, AccessTokenStorage, ConnectedApp, Result, Role, TokenHash, UserId,
    Workspace, WorkspaceId,
};
use time::OffsetDateTime;

use super::{Row, Store, failure, role_from_name};

#[async_trait]
impl AccessTokenStorage for Store {
    async fn set_access_token(
        &self,
        user: UserId,
        hash: &TokenHash,
        token: &AccessToken,
    ) -> Result<bool> {
        let app = token.app.as_ref();
        let previous_refresh = app.and_then(|app| app.previous_refresh);
        let result = sqlx::query(
            "INSERT INTO access_tokens
             (id, token_hash, user_id, workspace_id, name, read_only, created_at, last_used_at,
              client_id, expires_at, refresh_hash, previous_refresh_hash, refresh_seed,
              refreshed_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
             ON CONFLICT (id) DO UPDATE
             SET token_hash = excluded.token_hash, workspace_id = excluded.workspace_id,
                 name = excluded.name, read_only = excluded.read_only,
                 created_at = excluded.created_at, last_used_at = excluded.last_used_at,
                 client_id = excluded.client_id, expires_at = excluded.expires_at,
                 refresh_hash = excluded.refresh_hash,
                 previous_refresh_hash = excluded.previous_refresh_hash,
                 refresh_seed = excluded.refresh_seed, refreshed_at = excluded.refreshed_at
             WHERE access_tokens.user_id = excluded.user_id",
        )
        .bind(token.id.0)
        .bind(&hash.0[..])
        .bind(user.0)
        .bind(token.workspace.id.0)
        .bind(&token.name)
        .bind(token.read_only)
        .bind(token.created_at)
        .bind(token.last_used_at)
        .bind(app.map(|app| &app.client_id))
        .bind(app.map(|app| app.expires_at))
        .bind(app.map(|app| &app.refresh.0[..]))
        .bind(previous_refresh.as_ref().map(|hash| &hash.0[..]))
        .bind(app.map(|app| &app.seed[..]))
        .bind(app.map(|app| app.refreshed_at))
        .execute(&self.pool)
        .await
        .map_err(failure)?;
        Ok(result.rows_affected() > 0)
    }

    async fn access_tokens(&self, user: UserId) -> Result<Vec<AccessToken>> {
        let rows: Vec<AccessTokenRow> = sqlx::query_as(
            "SELECT access_tokens.*, workspaces.name AS workspace_name
             FROM access_tokens JOIN workspaces ON workspaces.id = access_tokens.workspace_id
             WHERE user_id = $1
             ORDER BY created_at DESC, access_tokens.id DESC",
        )
        .bind(user.0)
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?;
        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    async fn access_token(&self, hash: &TokenHash) -> Result<Option<(AccessToken, Role)>> {
        let row = sqlx::query(
            "SELECT access_tokens.*, workspaces.name AS workspace_name, memberships.role
             FROM access_tokens
             JOIN workspaces ON workspaces.id = access_tokens.workspace_id
             JOIN memberships ON memberships.workspace_id = access_tokens.workspace_id
                 AND memberships.user_id = access_tokens.user_id
             WHERE token_hash = $1",
        )
        .bind(&hash.0[..])
        .fetch_optional(&self.pool)
        .await
        .map_err(failure)?;
        let Some(row) = row else { return Ok(None) };
        let AccessTokenRow(token) = AccessTokenRow::from_row(&row).map_err(failure)?;
        let role: String = row.try_get("role").map_err(failure)?;
        Ok(Some((token, role_from_name(&role)?)))
    }

    async fn access_token_by_refresh(
        &self,
        refresh: &TokenHash,
    ) -> Result<Option<(UserId, AccessToken)>> {
        let row = sqlx::query(
            "SELECT access_tokens.*, workspaces.name AS workspace_name
             FROM access_tokens JOIN workspaces ON workspaces.id = access_tokens.workspace_id
             WHERE refresh_hash = $1 OR previous_refresh_hash = $1",
        )
        .bind(&refresh.0[..])
        .fetch_optional(&self.pool)
        .await
        .map_err(failure)?;
        let Some(row) = row else { return Ok(None) };
        let AccessTokenRow(token) = AccessTokenRow::from_row(&row).map_err(failure)?;
        Ok(Some((UserId(row.try_get("user_id").map_err(failure)?), token)))
    }

    async fn refresh_access_token(
        &self,
        id: AccessTokenId,
        hash: &TokenHash,
        app: &ConnectedApp,
    ) -> Result<bool> {
        let previous = app.previous_refresh.as_ref().map(|hash| &hash.0[..]);
        let result = sqlx::query(
            "UPDATE access_tokens
             SET token_hash = $1, expires_at = $2, refresh_hash = $3, previous_refresh_hash = $4,
                 refreshed_at = $5
             WHERE id = $6 AND (refresh_hash = $4 OR previous_refresh_hash = $4)",
        )
        .bind(&hash.0[..])
        .bind(app.expires_at)
        .bind(&app.refresh.0[..])
        .bind(previous)
        .bind(app.refreshed_at)
        .bind(id.0)
        .execute(&self.pool)
        .await
        .map_err(failure)?;
        Ok(result.rows_affected() > 0)
    }

    async fn set_access_token_used(&self, id: AccessTokenId, now: OffsetDateTime) -> Result<()> {
        sqlx::query("UPDATE access_tokens SET last_used_at = $1 WHERE id = $2")
            .bind(now)
            .bind(id.0)
            .execute(&self.pool)
            .await
            .map_err(failure)?;
        Ok(())
    }

    async fn delete_access_token(&self, user: UserId, id: AccessTokenId) -> Result<bool> {
        let result = sqlx::query("DELETE FROM access_tokens WHERE id = $1 AND user_id = $2")
            .bind(id.0)
            .bind(user.0)
            .execute(&self.pool)
            .await
            .map_err(failure)?;
        Ok(result.rows_affected() > 0)
    }
}

struct AccessTokenRow(AccessToken);

impl FromRow<'_, Row> for AccessTokenRow {
    fn from_row(row: &Row) -> sqlx::Result<Self> {
        let workspace = Workspace {
            id: WorkspaceId(row.try_get("workspace_id")?),
            name: row.try_get("workspace_name")?,
        };
        Ok(Self(AccessToken {
            id: AccessTokenId(row.try_get("id")?),
            name: row.try_get("name")?,
            workspace,
            read_only: row.try_get("read_only")?,
            created_at: row.try_get("created_at")?,
            last_used_at: row.try_get("last_used_at")?,
            app: connected_app(row)?,
        }))
    }
}

fn connected_app(row: &Row) -> sqlx::Result<Option<ConnectedApp>> {
    let Some(client_id) = row.try_get("client_id")? else { return Ok(None) };
    let previous: Option<Vec<u8>> = row.try_get("previous_refresh_hash")?;
    Ok(Some(ConnectedApp {
        client_id,
        expires_at: row.try_get("expires_at")?,
        refresh: TokenHash(bytes(row.try_get("refresh_hash")?)?),
        previous_refresh: previous.map(bytes).transpose()?.map(TokenHash),
        seed: bytes(row.try_get("refresh_seed")?)?,
        refreshed_at: row.try_get("refreshed_at")?,
    }))
}

fn bytes(stored: Vec<u8>) -> sqlx::Result<[u8; 32]> {
    stored.try_into().map_err(|_| sqlx::Error::Decode("not 32 bytes".into()))
}
