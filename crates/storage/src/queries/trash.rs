use async_trait::async_trait;
use sqlx::{FromRow, QueryBuilder, Row as _};
use tesseract_core::{RecordId, RecordPosition, Result, TrashStorage, TrashedRecord, WorkspaceId};
use time::OffsetDateTime;

use super::{Database, RecordRow, Row, Store, failure, push_any_of};

#[async_trait]
impl TrashStorage for Store {
    async fn trash_record(
        &self,
        workspace: WorkspaceId,
        record: RecordId,
        now: OffsetDateTime,
    ) -> Result<bool> {
        let result = sqlx::query(
            "UPDATE records SET deleted_at = $1
             WHERE id = $2 AND workspace_id = $3 AND deleted_at IS NULL",
        )
        .bind(now)
        .bind(record.0)
        .bind(workspace.0)
        .execute(&self.pool)
        .await
        .map_err(failure)?;
        Ok(result.rows_affected() > 0)
    }

    async fn restore_record(&self, workspace: WorkspaceId, record: RecordId) -> Result<()> {
        sqlx::query("UPDATE records SET deleted_at = NULL WHERE id = $1 AND workspace_id = $2")
            .bind(record.0)
            .bind(workspace.0)
            .execute(&self.pool)
            .await
            .map_err(failure)?;
        Ok(())
    }

    async fn trashed_records(
        &self,
        workspaces: &[WorkspaceId],
        after: Option<RecordPosition>,
        limit: u32,
    ) -> Result<Vec<TrashedRecord>> {
        let mut query = QueryBuilder::<Database>::new(
            "SELECT id, workspace_id, text, context, created_at, updated_at, deleted_at
             FROM records WHERE deleted_at IS NOT NULL AND workspace_id",
        );
        push_any_of(&mut query, workspaces.iter().map(|workspace| workspace.0));
        if let Some(RecordPosition { time, id }) = after {
            query.push(" AND (deleted_at, id) < (").push_bind(time);
            query.push(", ").push_bind(id.0).push(")");
        }
        query.push(" ORDER BY deleted_at DESC, id DESC LIMIT ").push_bind(i64::from(limit));
        let rows: Vec<TrashedRow> =
            query.build_query_as().fetch_all(&self.pool).await.map_err(failure)?;
        let (records, times): (Vec<_>, Vec<_>) =
            rows.into_iter().map(|TrashedRow(record, deleted_at)| (record, deleted_at)).unzip();
        let records = self.complete(records).await?;
        let trashed = records.into_iter().zip(times);
        Ok(trashed.map(|(record, deleted_at)| TrashedRecord { record, deleted_at }).collect())
    }

    async fn delete_trashed_record(
        &self,
        workspace: WorkspaceId,
        record: RecordId,
    ) -> Result<bool> {
        let result = sqlx::query(
            "DELETE FROM records WHERE id = $1 AND workspace_id = $2 AND deleted_at IS NOT NULL",
        )
        .bind(record.0)
        .bind(workspace.0)
        .execute(&self.pool)
        .await
        .map_err(failure)?;
        Ok(result.rows_affected() > 0)
    }

    async fn delete_records_trashed_before(&self, time: OffsetDateTime) -> Result<u64> {
        let result = sqlx::query("DELETE FROM records WHERE deleted_at < $1")
            .bind(time)
            .execute(&self.pool)
            .await
            .map_err(failure)?;
        Ok(result.rows_affected())
    }
}

struct TrashedRow(tesseract_core::Record, OffsetDateTime);

impl FromRow<'_, Row> for TrashedRow {
    fn from_row(row: &Row) -> sqlx::Result<Self> {
        Ok(Self(RecordRow::from_row(row)?.0, row.try_get("deleted_at")?))
    }
}
