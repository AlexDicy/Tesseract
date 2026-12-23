use std::collections::HashMap;

use async_trait::async_trait;
use sqlx::QueryBuilder;
use tesseract_core::{
    Code, CodeId, CodeStorage, FoundCode, PhotoId, RecordId, Result, WordMatch, WorkspaceId, fold,
};
use uuid::Uuid;

use super::{Database, MAX_VALUES, Store, failure, push_any_of};

#[async_trait]
impl CodeStorage for Store {
    async fn unread_photos(&self, max_attempts: u32) -> Result<Vec<PhotoId>> {
        let ids: Vec<Uuid> = sqlx::query_scalar(
            "SELECT id FROM photos WHERE NOT is_read AND is_complete AND read_attempts < $1
             ORDER BY id DESC",
        )
        .bind(i64::from(max_attempts))
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?;
        Ok(ids.into_iter().map(PhotoId).collect())
    }

    async fn count_read_attempt(&self, photo: PhotoId) -> Result<()> {
        sqlx::query("UPDATE photos SET read_attempts = read_attempts + 1 WHERE id = $1")
            .bind(photo.0)
            .execute(&self.pool)
            .await
            .map_err(failure)?;
        Ok(())
    }

    async fn set_codes(&self, photo: PhotoId, codes: &[Code]) -> Result<()> {
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        let result = sqlx::query("UPDATE photos SET is_read = TRUE WHERE id = $1 AND NOT is_read")
            .bind(photo.0)
            .execute(&mut *transaction)
            .await
            .map_err(failure)?;
        if result.rows_affected() == 0 {
            return Ok(());
        }
        for (position, code) in (0_i64..).zip(codes) {
            sqlx::query(
                "INSERT INTO photo_codes (id, photo_id, position, format, text, folded)
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(code.id.0)
            .bind(photo.0)
            .bind(position)
            .bind(&code.format)
            .bind(&code.text)
            .bind(fold(&code.text))
            .execute(&mut *transaction)
            .await
            .map_err(failure)?;
        }
        transaction.commit().await.map_err(failure)
    }

    async fn codes(
        &self,
        workspaces: &[WorkspaceId],
        records: &[RecordId],
    ) -> Result<Vec<(RecordId, Code)>> {
        let mut codes = Vec::new();
        for records in records.chunks(MAX_VALUES) {
            let mut query = QueryBuilder::<Database>::new(
                "SELECT photos.record_id, photo_codes.id, photo_codes.format, photo_codes.text
                 FROM photo_codes
                 JOIN photos ON photos.id = photo_codes.photo_id
                 JOIN records ON records.id = photos.record_id
                 WHERE records.deleted_at IS NULL AND records.workspace_id",
            );
            push_any_of(&mut query, workspaces.iter().map(|workspace| workspace.0));
            query.push(" AND photos.record_id");
            push_any_of(&mut query, records.iter().map(|record| record.0));
            query.push(" ORDER BY photos.position, photo_codes.position");
            let rows: Vec<(Uuid, Uuid, String, String)> =
                query.build_query_as().fetch_all(&self.pool).await.map_err(failure)?;
            codes.extend(rows.into_iter().map(|(record, id, format, text)| {
                (RecordId(record), Code { id: CodeId(id), format, text })
            }));
        }
        Ok(codes)
    }

    async fn codes_by_photo(&self, photos: &[PhotoId]) -> Result<HashMap<PhotoId, Vec<FoundCode>>> {
        let mut codes: HashMap<PhotoId, Vec<FoundCode>> = HashMap::new();
        for photos in photos.chunks(MAX_VALUES) {
            let mut query = QueryBuilder::<Database>::new(
                "SELECT photos.id, photo_codes.format, photo_codes.text
                 FROM photos LEFT JOIN photo_codes ON photo_codes.photo_id = photos.id
                 WHERE photos.is_read AND photos.id",
            );
            push_any_of(&mut query, photos.iter().map(|photo| photo.0));
            query.push(" ORDER BY photo_codes.position");
            let rows: Vec<(Uuid, Option<String>, Option<String>)> =
                query.build_query_as().fetch_all(&self.pool).await.map_err(failure)?;
            for (photo, format, text) in rows {
                let code = format.zip(text).map(|(format, text)| FoundCode { format, text });
                codes.entry(PhotoId(photo)).or_default().extend(code);
            }
        }
        Ok(codes)
    }

    async fn delete_code(
        &self,
        workspace: WorkspaceId,
        record: RecordId,
        code: CodeId,
    ) -> Result<bool> {
        let result = sqlx::query(
            "DELETE FROM photo_codes
             WHERE photo_id IN (
                 SELECT photos.id FROM photos JOIN records ON records.id = photos.record_id
                 WHERE records.id = $1 AND records.workspace_id = $2
                 AND records.deleted_at IS NULL
             )
             AND text = (
                 SELECT text FROM photo_codes JOIN photos ON photos.id = photo_codes.photo_id
                 WHERE photo_codes.id = $3 AND photos.record_id = $1
             )",
        )
        .bind(record.0)
        .bind(workspace.0)
        .bind(code.0)
        .execute(&self.pool)
        .await
        .map_err(failure)?;
        Ok(result.rows_affected() > 0)
    }

    async fn code_matches(
        &self,
        workspaces: &[WorkspaceId],
        parts: &[String],
    ) -> Result<Vec<WordMatch>> {
        if parts.is_empty() {
            return Ok(Vec::new());
        }
        let mut query = QueryBuilder::<Database>::new(
            "SELECT photos.record_id, photo_codes.folded
             FROM photo_codes
             JOIN photos ON photos.id = photo_codes.photo_id
             JOIN records ON records.id = photos.record_id
             WHERE records.deleted_at IS NULL AND records.workspace_id",
        );
        push_any_of(&mut query, workspaces.iter().map(|workspace| workspace.0));
        query.push(" AND (");
        let mut alternatives = query.separated(" OR ");
        for part in parts {
            // Folded parts contain none of the characters that have a meaning here.
            alternatives
                .push("photo_codes.folded LIKE ")
                .push_bind_unseparated(format!("%{part}%"));
        }
        query.push(")");
        let codes: Vec<(Uuid, String)> =
            query.build_query_as().fetch_all(&self.pool).await.map_err(failure)?;
        let matches = codes.iter().flat_map(|(record, code)| {
            let found = parts.iter().filter(|part| code.contains(part.as_str()));
            found.map(|part| WordMatch { word: part.clone(), record: RecordId(*record) })
        });
        Ok(matches.collect())
    }
}
