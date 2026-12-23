use async_trait::async_trait;
use sqlx::{FromRow, QueryBuilder, Row as _};
use tesseract_core::{
    Error, Location, Place, PlaceId, PlaceStorage, RecordId, Result, WorkspaceId,
};
use uuid::Uuid;

use super::{Database, MAX_VALUES, Row, Store, failure};

/// Makes a place unknown for items in the trash. An item has only one count without a place, so
/// that one is added to it first.
const FORGET_IN_TRASH: [&str; 3] = [
    "UPDATE stock SET count = count + coalesce((
         SELECT unknown.count FROM stock AS unknown
         WHERE unknown.record_id = stock.record_id AND unknown.place_id IS NULL
     ), 0)
     WHERE place_id = $1 AND record_id IN (
         SELECT id FROM records WHERE workspace_id = $2 AND deleted_at IS NOT NULL
     )",
    "DELETE FROM stock WHERE place_id IS NULL AND record_id IN (
         SELECT records.id FROM records JOIN stock ON stock.record_id = records.id
         WHERE stock.place_id = $1 AND workspace_id = $2 AND deleted_at IS NOT NULL
     )",
    "UPDATE stock SET place_id = NULL
     WHERE place_id = $1 AND record_id IN (
         SELECT id FROM records WHERE workspace_id = $2 AND deleted_at IS NOT NULL
     )",
];

#[async_trait]
impl PlaceStorage for Store {
    async fn places(&self, workspace: WorkspaceId) -> Result<Vec<Place>> {
        let rows: Vec<PlaceRow> = sqlx::query_as(
            "SELECT id, parent_id, name, latitude, longitude FROM places
             WHERE workspace_id = $1
             ORDER BY name_lower, id",
        )
        .bind(workspace.0)
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?;
        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    async fn insert_place(&self, workspace: WorkspaceId, place: &Place) -> Result<bool> {
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        let result = sqlx::query(
            "INSERT INTO places
             (id, workspace_id, parent_id, name, name_lower, latitude, longitude)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(place.id.0)
        .bind(workspace.0)
        .bind(place.parent.map(|parent| parent.0))
        .bind(&place.name)
        .bind(place.name.to_lowercase())
        .bind(place.location.map(|location| location.latitude()))
        .bind(place.location.map(|location| location.longitude()))
        .execute(&mut *transaction)
        .await
        .map_err(place_failure)?;
        if result.rows_affected() == 0 {
            return Ok(false);
        }
        require_parent(&mut transaction, workspace, place).await?;
        transaction.commit().await.map_err(failure)?;
        Ok(true)
    }

    async fn update_place(&self, workspace: WorkspaceId, place: &Place) -> Result<bool> {
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        // Locks the workspace. Otherwise two places could move into each other at the same time.
        sqlx::query("UPDATE workspaces SET name = name WHERE id = $1")
            .bind(workspace.0)
            .execute(&mut *transaction)
            .await
            .map_err(failure)?;
        require_parent(&mut transaction, workspace, place).await?;
        let result = sqlx::query(
            "UPDATE places
             SET parent_id = $1, name = $2, name_lower = $3, latitude = $4, longitude = $5
             WHERE id = $6 AND workspace_id = $7",
        )
        .bind(place.parent.map(|parent| parent.0))
        .bind(&place.name)
        .bind(place.name.to_lowercase())
        .bind(place.location.map(|location| location.latitude()))
        .bind(place.location.map(|location| location.longitude()))
        .bind(place.id.0)
        .bind(workspace.0)
        .execute(&mut *transaction)
        .await
        .map_err(place_failure)?;
        transaction.commit().await.map_err(failure)?;
        Ok(result.rows_affected() > 0)
    }

    async fn delete_place(&self, workspace: WorkspaceId, id: PlaceId) -> Result<bool> {
        let mut transaction = self.pool.begin().await.map_err(failure)?;
        for forget in FORGET_IN_TRASH {
            sqlx::query(forget)
                .bind(id.0)
                .bind(workspace.0)
                .execute(&mut *transaction)
                .await
                .map_err(failure)?;
        }
        let result = sqlx::query("DELETE FROM places WHERE id = $1 AND workspace_id = $2")
            .bind(id.0)
            .bind(workspace.0)
            .execute(&mut *transaction)
            .await
            .map_err(|error| match error.as_database_error() {
                Some(cause) if cause.is_foreign_key_violation() => Error::PlaceNotEmpty,
                _ => failure(error),
            })?;
        transaction.commit().await.map_err(failure)?;
        Ok(result.rows_affected() > 0)
    }

    async fn records_in_places(
        &self,
        workspace: WorkspaceId,
        places: &[PlaceId],
    ) -> Result<Vec<(PlaceId, RecordId)>> {
        let mut found = Vec::new();
        for places in places.chunks(MAX_VALUES) {
            let mut query = QueryBuilder::<Database>::new(
                "SELECT stock.place_id, stock.record_id
                 FROM stock JOIN records ON records.id = stock.record_id
                 WHERE records.deleted_at IS NULL AND records.workspace_id = ",
            );
            query.push_bind(workspace.0).push(" AND stock.place_id IN (");
            let mut list = query.separated(", ");
            for place in places {
                list.push_bind(place.0);
            }
            query.push(")");
            let rows: Vec<(Uuid, Uuid)> =
                query.build_query_as().fetch_all(&self.pool).await.map_err(failure)?;
            found.extend(rows.into_iter().map(|(place, id)| (PlaceId(place), RecordId(id))));
        }
        Ok(found)
    }
}

/// Checks that the parent is in the same workspace, and not inside the place itself.
async fn require_parent(
    connection: &mut super::Connection,
    workspace: WorkspaceId,
    place: &Place,
) -> Result<()> {
    let Some(parent) = place.parent else { return Ok(()) };
    let around: Vec<Uuid> = sqlx::query_scalar(
        "WITH RECURSIVE around (id, parent_id) AS (
             SELECT id, parent_id FROM places WHERE id = $1 AND workspace_id = $2
             UNION
             SELECT places.id, places.parent_id
             FROM places JOIN around ON places.id = around.parent_id
         )
         SELECT id FROM around",
    )
    .bind(parent.0)
    .bind(workspace.0)
    .fetch_all(connection)
    .await
    .map_err(failure)?;
    if around.is_empty() {
        Err(Error::NotFound("place"))
    } else if around.contains(&place.id.0) {
        Err(Error::Invalid("a place cannot be inside itself"))
    } else {
        Ok(())
    }
}

fn place_failure(error: sqlx::Error) -> Error {
    match error.as_database_error() {
        Some(cause) if cause.is_unique_violation() => Error::AlreadyExists("place"),
        Some(cause) if cause.is_foreign_key_violation() => Error::NotFound("place"),
        _ => failure(error),
    }
}

struct PlaceRow(Place);

impl FromRow<'_, Row> for PlaceRow {
    fn from_row(row: &Row) -> sqlx::Result<Self> {
        let latitude: Option<f64> = row.try_get("latitude")?;
        let longitude: Option<f64> = row.try_get("longitude")?;
        let location = latitude
            .zip(longitude)
            .map(|(latitude, longitude)| Location::new(latitude, longitude))
            .transpose()
            .map_err(|error| sqlx::Error::Decode(error.into()))?;
        Ok(Self(Place {
            id: PlaceId(row.try_get("id")?),
            parent: row.try_get::<Option<Uuid>, _>("parent_id")?.map(PlaceId),
            name: row.try_get("name")?,
            location,
        }))
    }
}
