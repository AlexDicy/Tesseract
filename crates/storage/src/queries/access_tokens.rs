use async_trait::async_trait;
use sqlx::{FromRow, QueryBuilder, Row as _};
use tesseract_core::{
    AccessToken, AccessTokenId, AccessTokenStorage, AppRights, ConnectedApp, Result, TokenHash,
    UserId, Workspace, WorkspaceId,
};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{Database, Row, Store, failure};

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
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        let result = sqlx::query(
            "INSERT INTO access_tokens
             (id, token_hash, user_id, workspace_id, name, read_only, created_at, last_used_at,
              client_id, expires_at, refresh_hash, previous_refresh_hash, refresh_seed,
              refreshed_at, can_change_texts, can_see_photos, can_delete_and_restore, can_move)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16,
                     $17, $18)
             ON CONFLICT (id) DO UPDATE
             SET token_hash = excluded.token_hash, workspace_id = excluded.workspace_id,
                 name = excluded.name, read_only = excluded.read_only,
                 created_at = excluded.created_at, last_used_at = excluded.last_used_at,
                 client_id = excluded.client_id, expires_at = excluded.expires_at,
                 refresh_hash = excluded.refresh_hash,
                 previous_refresh_hash = excluded.previous_refresh_hash,
                 refresh_seed = excluded.refresh_seed, refreshed_at = excluded.refreshed_at,
                 can_change_texts = excluded.can_change_texts,
                 can_see_photos = excluded.can_see_photos,
                 can_delete_and_restore = excluded.can_delete_and_restore,
                 can_move = excluded.can_move
             WHERE access_tokens.user_id = excluded.user_id",
        )
        .bind(token.id.0)
        .bind(&hash.0[..])
        .bind(user.0)
        .bind(token.workspace.id.0)
        .bind(&token.name)
        .bind(token.rights.read_only)
        .bind(token.created_at)
        .bind(token.last_used_at)
        .bind(app.map(|app| &app.client_id))
        .bind(app.map(|app| app.expires_at))
        .bind(app.map(|app| &app.refresh.0[..]))
        .bind(previous_refresh.as_ref().map(|hash| &hash.0[..]))
        .bind(app.map(|app| &app.seed[..]))
        .bind(app.map(|app| app.refreshed_at))
        .bind(token.rights.can_change_texts)
        .bind(token.rights.can_see_photos)
        .bind(token.rights.can_delete_and_restore)
        .bind(token.rights.can_move)
        .execute(&mut *transaction)
        .await
        .map_err(failure)?;
        if result.rows_affected() == 0 {
            return Ok(false);
        }
        sqlx::query("DELETE FROM access_token_workspaces WHERE access_token_id = $1")
            .bind(token.id.0)
            .execute(&mut *transaction)
            .await
            .map_err(failure)?;
        for workspace in &token.other_workspaces {
            sqlx::query(
                "INSERT INTO access_token_workspaces (access_token_id, user_id, workspace_id)
                 VALUES ($1, $2, $3)",
            )
            .bind(token.id.0)
            .bind(user.0)
            .bind(workspace.id.0)
            .execute(&mut *transaction)
            .await
            .map_err(failure)?;
        }
        transaction.commit().await.map_err(failure)?;
        Ok(true)
    }

    async fn access_tokens(&self, user: UserId) -> Result<Vec<AccessToken>> {
        let mut query = select_access_tokens();
        query.push("user_id = ").push_bind(user.0);
        query.push(" ORDER BY created_at DESC, access_tokens.id DESC");
        let found = self.read_access_tokens(query).await?;
        Ok(found.into_iter().map(|(_, token)| token).collect())
    }

    async fn access_token(&self, hash: &TokenHash) -> Result<Option<(UserId, AccessToken)>> {
        let mut query = select_access_tokens();
        query.push("token_hash = ").push_bind(&hash.0[..]);
        Ok(self.read_access_tokens(query).await?.pop())
    }

    async fn access_token_by_refresh(
        &self,
        refresh: &TokenHash,
    ) -> Result<Option<(UserId, AccessToken)>> {
        let mut query = select_access_tokens();
        query.push("refresh_hash = ").push_bind(&refresh.0[..]);
        query.push(" OR previous_refresh_hash = ").push_bind(&refresh.0[..]);
        Ok(self.read_access_tokens(query).await?.pop())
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

    async fn set_app_rights(
        &self,
        user: UserId,
        id: AccessTokenId,
        rights: AppRights,
    ) -> Result<bool> {
        let result = sqlx::query(
            "UPDATE access_tokens
             SET read_only = $3, can_change_texts = $4, can_see_photos = $5,
                 can_delete_and_restore = $6, can_move = $7
             WHERE id = $1 AND user_id = $2",
        )
        .bind(id.0)
        .bind(user.0)
        .bind(rights.read_only)
        .bind(rights.can_change_texts)
        .bind(rights.can_see_photos)
        .bind(rights.can_delete_and_restore)
        .bind(rights.can_move)
        .execute(&self.pool)
        .await
        .map_err(failure)?;
        Ok(result.rows_affected() > 0)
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

impl Store {
    async fn read_access_tokens(
        &self,
        mut query: QueryBuilder<Database>,
    ) -> Result<Vec<(UserId, AccessToken)>> {
        let rows = query.build().fetch_all(&self.pool).await.map_err(failure)?;
        let mut found = Vec::with_capacity(rows.len());
        for row in &rows {
            let user = UserId(row.try_get("user_id").map_err(failure)?);
            let AccessTokenRow(mut token) = AccessTokenRow::from_row(row).map_err(failure)?;
            token.other_workspaces = self.other_workspaces(token.id).await?;
            found.push((user, token));
        }
        Ok(found)
    }

    async fn other_workspaces(&self, token: AccessTokenId) -> Result<Vec<Workspace>> {
        let rows: Vec<(Uuid, String)> = sqlx::query_as(
            "SELECT workspaces.id, workspaces.name
             FROM access_token_workspaces
             JOIN workspaces ON workspaces.id = access_token_workspaces.workspace_id
             WHERE access_token_id = $1
             ORDER BY workspaces.id",
        )
        .bind(token.0)
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?;
        Ok(rows.into_iter().map(|(id, name)| Workspace { id: WorkspaceId(id), name }).collect())
    }
}

/// Continue with a condition.
fn select_access_tokens() -> QueryBuilder<Database> {
    QueryBuilder::new(
        "SELECT access_tokens.*, workspaces.name AS workspace_name
         FROM access_tokens JOIN workspaces ON workspaces.id = access_tokens.workspace_id
         WHERE ",
    )
}

/// Without the other workspaces.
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
            other_workspaces: Vec::new(),
            rights: AppRights {
                read_only: row.try_get("read_only")?,
                can_change_texts: row.try_get("can_change_texts")?,
                can_see_photos: row.try_get("can_see_photos")?,
                can_delete_and_restore: row.try_get("can_delete_and_restore")?,
                can_move: row.try_get("can_move")?,
            },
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
