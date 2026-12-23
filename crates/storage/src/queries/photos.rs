use async_trait::async_trait;
use tesseract_core::{Photo, PhotoId, PhotoStorage, Result, WorkspaceId};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{Store, failure};

#[async_trait]
impl PhotoStorage for Store {
    async fn insert_photo(
        &self,
        workspace: WorkspaceId,
        id: PhotoId,
        created_at: OffsetDateTime,
    ) -> Result<bool> {
        let result = sqlx::query(
            "INSERT INTO photos (id, workspace_id, is_complete, created_at)
             VALUES ($1, $2, FALSE, $3)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(id.0)
        .bind(workspace.0)
        .bind(created_at)
        .execute(&self.pool)
        .await
        .map_err(failure)?;
        Ok(result.rows_affected() > 0)
    }

    async fn photo(&self, workspace: WorkspaceId, id: PhotoId) -> Result<Option<Photo>> {
        let is_complete: Option<bool> = sqlx::query_scalar(
            "SELECT is_complete FROM photos WHERE id = $1 AND workspace_id = $2",
        )
        .bind(id.0)
        .bind(workspace.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(failure)?;
        Ok(is_complete.map(|is_complete| Photo { id, is_complete }))
    }

    async fn set_photo_complete(&self, id: PhotoId) -> Result<()> {
        sqlx::query("UPDATE photos SET is_complete = TRUE WHERE id = $1")
            .bind(id.0)
            .execute(&self.pool)
            .await
            .map_err(failure)?;
        Ok(())
    }

    async fn discard_unused_photos(&self, before: OffsetDateTime) -> Result<Vec<PhotoId>> {
        let ids: Vec<Uuid> = sqlx::query_scalar(
            "UPDATE photos SET is_complete = FALSE
             WHERE record_id IS NULL AND created_at < $1
             RETURNING id",
        )
        .bind(before)
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?;
        Ok(ids.into_iter().map(PhotoId).collect())
    }

    async fn delete_photo(&self, id: PhotoId) -> Result<()> {
        sqlx::query("DELETE FROM photos WHERE id = $1")
            .bind(id.0)
            .execute(&self.pool)
            .await
            .map_err(failure)?;
        Ok(())
    }
}
