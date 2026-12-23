use async_trait::async_trait;
use tesseract_core::{Error, Person, PersonStorage, Result, User, UserId, Workspace};
use time::OffsetDateTime;
use uuid::Uuid;

use super::workspaces::insert_workspace;
use super::{Store, failure};

#[async_trait]
impl PersonStorage for Store {
    async fn create_user(&self, user: &User, workspace: &Workspace) -> Result<()> {
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        sqlx::query(
            "INSERT INTO users (id, name, name_lower, is_administrator)
             VALUES ($1, $2, $3, NOT EXISTS (SELECT 1 FROM users))",
        )
        .bind(user.id.0)
        .bind(&user.name)
        .bind(user.name.to_lowercase())
        .execute(&mut *transaction)
        .await
        .map_err(name_failure)?;
        if !insert_workspace(&mut transaction, workspace, user.id).await? {
            return Err(Error::AlreadyExists("workspace"));
        }
        transaction.commit().await.map_err(failure)
    }

    async fn user(&self, id: UserId) -> Result<Option<User>> {
        let name: Option<String> = sqlx::query_scalar("SELECT name FROM users WHERE id = $1")
            .bind(id.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(failure)?;
        Ok(name.map(|name| User { id, name }))
    }

    async fn user_by_name(&self, name: &str) -> Result<Option<User>> {
        let row: Option<(Uuid, String)> =
            sqlx::query_as("SELECT id, name FROM users WHERE name_lower = $1")
                .bind(name.to_lowercase())
                .fetch_optional(&self.pool)
                .await
                .map_err(failure)?;
        Ok(row.map(|(id, name)| User { id: UserId(id), name }))
    }

    async fn rename_user(&self, user: &User) -> Result<()> {
        sqlx::query("UPDATE users SET name = $1, name_lower = $2 WHERE id = $3")
            .bind(&user.name)
            .bind(user.name.to_lowercase())
            .bind(user.id.0)
            .execute(&self.pool)
            .await
            .map_err(name_failure)?;
        Ok(())
    }

    async fn people(&self, now: OffsetDateTime) -> Result<Vec<Person>> {
        let rows: Vec<(Uuid, String, bool, bool, Option<OffsetDateTime>)> = sqlx::query_as(
            "SELECT users.id, users.name, users.is_administrator,
                 EXISTS (SELECT 1 FROM sign_ins WHERE sign_ins.user_id = users.id),
                 invitations.expires_at
             FROM users LEFT JOIN invitations
                 ON invitations.user_id = users.id AND invitations.expires_at > $1
             ORDER BY users.name_lower",
        )
        .bind(now)
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?;
        Ok(rows
            .into_iter()
            .map(|(id, name, is_administrator, can_sign_in, invited_until)| Person {
                user: User { id: UserId(id), name },
                is_administrator,
                can_sign_in,
                invited_until,
            })
            .collect())
    }

    async fn is_administrator(&self, id: UserId) -> Result<bool> {
        let found = sqlx::query_scalar("SELECT is_administrator FROM users WHERE id = $1")
            .bind(id.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(failure)?;
        Ok(found.unwrap_or(false))
    }

    async fn set_administrator(&self, id: UserId, is_administrator: bool) -> Result<()> {
        sqlx::query("UPDATE users SET is_administrator = $1 WHERE id = $2")
            .bind(is_administrator)
            .bind(id.0)
            .execute(&self.pool)
            .await
            .map_err(failure)?;
        Ok(())
    }

    async fn delete_unused_user(&self, id: UserId) -> Result<bool> {
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        sqlx::query(
            "DELETE FROM workspaces
             WHERE id IN (
                 SELECT workspace_id FROM memberships WHERE user_id = $1 AND role = 'owner'
             )
             AND NOT EXISTS (
                 SELECT 1 FROM memberships
                 WHERE workspace_id = workspaces.id AND user_id <> $1 AND role = 'owner'
             )
             AND NOT EXISTS (SELECT 1 FROM records WHERE workspace_id = workspaces.id)
             AND NOT EXISTS (SELECT 1 FROM photos WHERE workspace_id = workspaces.id)",
        )
        .bind(id.0)
        .execute(&mut *transaction)
        .await
        .map_err(failure)?;
        // A workspace that is left and has no other owner is in use.
        let result = sqlx::query(
            "DELETE FROM users
             WHERE id = $1
             AND NOT EXISTS (SELECT 1 FROM sign_ins WHERE user_id = $1)
             AND NOT EXISTS (
                 SELECT 1 FROM memberships AS own
                 WHERE own.user_id = $1 AND own.role = 'owner' AND NOT EXISTS (
                     SELECT 1 FROM memberships AS other
                     WHERE other.workspace_id = own.workspace_id
                     AND other.user_id <> $1 AND other.role = 'owner'
                 )
             )",
        )
        .bind(id.0)
        .execute(&mut *transaction)
        .await
        .map_err(failure)?;
        if result.rows_affected() == 0 {
            return Ok(false);
        }
        transaction.commit().await.map_err(failure)?;
        Ok(true)
    }
}

fn name_failure(error: sqlx::Error) -> Error {
    match error.as_database_error() {
        Some(cause) if cause.is_unique_violation() => Error::AlreadyExists("user"),
        _ => failure(error),
    }
}
