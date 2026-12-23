use async_trait::async_trait;
use sqlx::QueryBuilder;
use tesseract_core::{
    Embedding, PhotoId, PhotoSearchStorage, RecordId, Result, Similarity, WorkspaceId,
};
use uuid::Uuid;

use super::{Database, SIMILARITY, Store, failure, push_any_of, vector_value};

#[async_trait]
impl PhotoSearchStorage for Store {
    async fn photos_without_embedding(
        &self,
        model: &str,
        max_attempts: u32,
        limit: u32,
    ) -> Result<Vec<PhotoId>> {
        let ids: Vec<Uuid> = sqlx::query_scalar(
            "SELECT id FROM photos
             WHERE is_complete AND embedding_attempts < $1 AND NOT EXISTS (
                 SELECT 1 FROM photo_embeddings WHERE photo_id = photos.id AND model = $2
             )
             ORDER BY id DESC LIMIT $3",
        )
        .bind(i64::from(max_attempts))
        .bind(model)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?;
        Ok(ids.into_iter().map(PhotoId).collect())
    }

    async fn count_embedding_attempt(&self, photo: PhotoId) -> Result<()> {
        sqlx::query("UPDATE photos SET embedding_attempts = embedding_attempts + 1 WHERE id = $1")
            .bind(photo.0)
            .execute(&self.pool)
            .await
            .map_err(failure)?;
        Ok(())
    }

    async fn set_photo_embedding(&self, photo: PhotoId, embedding: Embedding<'_>) -> Result<()> {
        sqlx::query(
            "INSERT INTO photo_embeddings (photo_id, model, vector)
             SELECT id, $1, $2 FROM photos WHERE id = $3
             ON CONFLICT (photo_id)
             DO UPDATE SET model = excluded.model, vector = excluded.vector",
        )
        .bind(embedding.model)
        .bind(vector_value(embedding.vector))
        .bind(photo.0)
        .execute(&self.pool)
        .await
        .map_err(failure)?;
        Ok(())
    }

    async fn has_photo_embeddings(&self, model: &str) -> Result<bool> {
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM photo_embeddings WHERE model = $1)")
            .bind(model)
            .fetch_one(&self.pool)
            .await
            .map_err(failure)
    }

    async fn photo_similarities(
        &self,
        workspaces: &[WorkspaceId],
        question: Embedding<'_>,
    ) -> Result<Vec<Similarity>> {
        let mut query = QueryBuilder::<Database>::new("SELECT records.id, max(");
        query.push(SIMILARITY).push_bind(vector_value(question.vector)).push(
            ")) FROM photo_embeddings AS embeddings
             JOIN photos ON photos.id = embeddings.photo_id
             JOIN records ON records.id = photos.record_id
             WHERE records.deleted_at IS NULL AND embeddings.model = ",
        );
        query.push_bind(question.model).push(" AND records.workspace_id");
        push_any_of(&mut query, workspaces.iter().map(|workspace| workspace.0));
        query.push(" GROUP BY records.id");
        let rows: Vec<(Uuid, f64)> =
            query.build_query_as().fetch_all(&self.pool).await.map_err(failure)?;
        Ok(rows
            .into_iter()
            .map(|(id, value)| Similarity { record: RecordId(id), value: value as f32 })
            .collect())
    }
}
