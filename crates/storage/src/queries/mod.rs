mod access_tokens;
mod codes;
mod items;
mod people;
mod photo_search;
mod photos;
mod places;
mod search;
mod sign_in;
mod trash;
mod versions;
mod workspaces;

use async_trait::async_trait;
use sqlx::{FromRow, QueryBuilder, Row as _};
use tesseract_core::{
    Error, LastChange, PlaceId, Record, RecordId, RecordPosition, Result, SearchIndex, Storage,
    Version, WorkspaceId,
};
use time::OffsetDateTime;
use uuid::Uuid;

use self::items::set_stock_and_photos;
use self::search::{insert_words, upsert_embedding};
use self::versions::insert_version;
use super::{Connection, Database, Row, SIMILARITY, Store, is_temporary, vector_value};

/// Databases limit the number of values in one query.
const MAX_VALUES: usize = 1_000;

#[async_trait]
impl Storage for Store {
    async fn ping(&self) -> Result<()> {
        sqlx::query("SELECT 1").execute(&self.pool).await.map_err(failure)?;
        Ok(())
    }

    async fn insert_record(
        &self,
        workspace: WorkspaceId,
        record: &Record,
        versions: &[Version],
        index: SearchIndex<'_>,
    ) -> Result<bool> {
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        let result = sqlx::query(
            "INSERT INTO records (id, workspace_id, text, context, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(record.id.0)
        .bind(workspace.0)
        .bind(&record.text)
        .bind(&record.context)
        .bind(record.created_at)
        .bind(record.updated_at)
        .execute(&mut *transaction)
        .await
        .map_err(failure)?;
        if result.rows_affected() == 0 {
            return Ok(false);
        }
        for version in versions {
            insert_version(&mut transaction, record.id, version).await?;
        }
        set_stock_and_photos(&mut transaction, workspace, record).await?;
        insert_words(&mut transaction, workspace, record.id, index.words).await?;
        upsert_embedding(&mut transaction, record, index.embedding).await?;
        transaction.commit().await.map_err(failure)?;
        Ok(true)
    }

    async fn update_record(
        &self,
        workspace: WorkspaceId,
        record: &Record,
        last_change: OffsetDateTime,
        replaced: Option<&Version>,
        index: SearchIndex<'_>,
    ) -> Result<bool> {
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        let result = sqlx::query(
            "UPDATE records SET text = $1, context = $2, updated_at = $3
             WHERE id = $4 AND workspace_id = $5
               AND deleted_at IS NULL AND updated_at = $6",
        )
        .bind(&record.text)
        .bind(&record.context)
        .bind(record.updated_at)
        .bind(record.id.0)
        .bind(workspace.0)
        .bind(last_change)
        .execute(&mut *transaction)
        .await
        .map_err(failure)?;
        if result.rows_affected() == 0 {
            return Ok(false);
        }
        if let Some(version) = replaced {
            insert_version(&mut transaction, record.id, version).await?;
        }
        for outdated in [
            "DELETE FROM record_words WHERE record_id = $1",
            "DELETE FROM embeddings WHERE record_id = $1",
        ] {
            sqlx::query(outdated)
                .bind(record.id.0)
                .execute(&mut *transaction)
                .await
                .map_err(failure)?;
        }
        set_stock_and_photos(&mut transaction, workspace, record).await?;
        insert_words(&mut transaction, workspace, record.id, index.words).await?;
        upsert_embedding(&mut transaction, record, index.embedding).await?;
        transaction.commit().await.map_err(failure)?;
        Ok(true)
    }

    async fn versions(&self, record: RecordId) -> Result<Vec<Version>> {
        self.versions_of(record).await
    }

    async fn workspace_of(&self, record: RecordId) -> Result<Option<WorkspaceId>> {
        let workspace = sqlx::query_scalar("SELECT workspace_id FROM records WHERE id = $1")
            .bind(record.0)
            .fetch_optional(&self.pool)
            .await
            .map_err(failure)?;
        Ok(workspace.map(WorkspaceId))
    }

    async fn move_record(&self, from: WorkspaceId, record: &Record) -> Result<bool> {
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        let result = sqlx::query(
            "UPDATE records SET workspace_id = $1
             WHERE id = $2 AND workspace_id = $3 AND updated_at = $4 AND deleted_at IS NULL",
        )
        .bind(record.workspace.0)
        .bind(record.id.0)
        .bind(from.0)
        .bind(record.updated_at)
        .execute(&mut *transaction)
        .await
        .map_err(failure)?;
        if result.rows_affected() == 0 {
            return Ok(false);
        }
        for follow in [
            "UPDATE record_words SET workspace_id = $1 WHERE record_id = $2",
            "UPDATE photos SET workspace_id = $1 WHERE record_id = $2",
        ] {
            sqlx::query(follow)
                .bind(record.workspace.0)
                .bind(record.id.0)
                .execute(&mut *transaction)
                .await
                .map_err(failure)?;
        }
        set_stock_and_photos(&mut transaction, record.workspace, record).await?;
        transaction.commit().await.map_err(failure)?;
        Ok(true)
    }

    async fn records(&self, workspaces: &[WorkspaceId], ids: &[RecordId]) -> Result<Vec<Record>> {
        let mut records = Vec::with_capacity(ids.len());
        for ids in ids.chunks(MAX_VALUES) {
            let mut query = select_records();
            query.push("deleted_at IS NULL AND workspace_id");
            push_any_of(&mut query, workspaces.iter().map(|workspace| workspace.0));
            query.push(" AND id");
            push_any_of(&mut query, ids.iter().map(|id| id.0));
            records.extend(self.read_records(query).await?);
        }
        Ok(records)
    }

    async fn recent_records(
        &self,
        workspace: WorkspaceId,
        places: Option<&[PlaceId]>,
        after: Option<RecordPosition>,
        limit: u32,
    ) -> Result<Vec<Record>> {
        let mut query = select_records();
        query.push("deleted_at IS NULL AND workspace_id = ").push_bind(workspace.0);
        if let Some(RecordPosition { time, id }) = after {
            query.push(" AND (created_at, id) < (").push_bind(time);
            query.push(", ").push_bind(id.0).push(")");
        }
        if let Some(places) = places {
            query.push(" AND id IN (SELECT record_id FROM stock WHERE place_id");
            push_any_of(&mut query, places.iter().map(|place| place.0));
            query.push(")");
        }
        query.push(" ORDER BY created_at DESC, id DESC LIMIT ").push_bind(i64::from(limit));
        self.read_records(query).await
    }

    async fn last_changes(&self, workspaces: &[WorkspaceId]) -> Result<Vec<LastChange>> {
        let mut query = QueryBuilder::<Database>::new(
            "SELECT id, workspace_id, updated_at FROM records
             WHERE deleted_at IS NULL AND workspace_id",
        );
        push_any_of(&mut query, workspaces.iter().map(|workspace| workspace.0));
        let rows: Vec<(Uuid, Uuid, OffsetDateTime)> =
            query.build_query_as().fetch_all(&self.pool).await.map_err(failure)?;
        let changes = rows.into_iter().map(|(record, workspace, time)| LastChange {
            record: RecordId(record),
            workspace: WorkspaceId(workspace),
            time,
        });
        Ok(changes.collect())
    }
}

impl Store {
    /// For a query that starts with [`select_records`].
    async fn read_records(&self, mut query: QueryBuilder<Database>) -> Result<Vec<Record>> {
        let rows: Vec<RecordRow> =
            query.build_query_as().fetch_all(&self.pool).await.map_err(failure)?;
        self.complete(rows.into_iter().map(|row| row.0).collect()).await
    }
}

/// Continue with a condition.
fn select_records() -> QueryBuilder<Database> {
    QueryBuilder::new(
        "SELECT id, workspace_id, text, context, created_at, updated_at FROM records WHERE ",
    )
}

/// Continues a condition after the name of a column. There must be at least one value.
fn push_any_of<'a, T>(query: &mut QueryBuilder<Database>, values: impl IntoIterator<Item = T>)
where
    T: sqlx::Encode<'a, Database> + sqlx::Type<Database> + 'a,
{
    query.push(" IN (");
    let mut list = query.separated(", ");
    for value in values {
        list.push_bind(value);
    }
    query.push(")");
}

pub fn failure(error: sqlx::Error) -> Error {
    let temporary = match &error {
        sqlx::Error::Io(_) | sqlx::Error::PoolTimedOut => true,
        sqlx::Error::Database(cause) => cause.code().is_some_and(|code| is_temporary(&code)),
        _ => false,
    };
    if temporary { Error::unavailable(error) } else { Error::storage(error) }
}

/// Without stock and photos.
struct RecordRow(Record);

impl FromRow<'_, Row> for RecordRow {
    fn from_row(row: &Row) -> sqlx::Result<Self> {
        Ok(Self(Record {
            id: RecordId(row.try_get("id")?),
            workspace: WorkspaceId(row.try_get("workspace_id")?),
            text: row.try_get("text")?,
            context: row.try_get("context")?,
            stock: Vec::new(),
            photos: Vec::new(),
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        }))
    }
}
