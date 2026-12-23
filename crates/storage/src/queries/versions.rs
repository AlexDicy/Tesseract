use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use tesseract_core::{PastPlace, PastStock, PlaceId, RecordId, Result, Version, VersionId};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{Connection, Store, failure};

/// The stock of a version, as in the database. Rows would only be needed to search in them.
#[derive(Serialize, Deserialize)]
struct StoredStock {
    count: u32,
    place: Option<StoredPlace>,
}

#[derive(Serialize, Deserialize)]
struct StoredPlace {
    id: Uuid,
    path: Vec<String>,
}

impl From<&PastStock> for StoredStock {
    fn from(PastStock { count, place }: &PastStock) -> Self {
        let place = place.as_ref();
        let place = place.map(|place| StoredPlace { id: place.id.0, path: place.path.clone() });
        Self { count: *count, place }
    }
}

impl From<StoredStock> for PastStock {
    fn from(StoredStock { count, place }: StoredStock) -> Self {
        let place = place.map(|StoredPlace { id, path }| PastPlace { id: PlaceId(id), path });
        Self { count, place }
    }
}

impl Store {
    pub(super) async fn versions_of(&self, record: RecordId) -> Result<Vec<Version>> {
        type Columns = (Uuid, String, Option<String>, Json<Vec<StoredStock>>, OffsetDateTime);
        let rows: Vec<Columns> = sqlx::query_as(
            "SELECT id, text, context, stock, saved_at FROM record_versions
             WHERE record_id = $1
             ORDER BY id DESC",
        )
        .bind(record.0)
        .fetch_all(&self.pool)
        .await
        .map_err(failure)?;
        Ok(rows
            .into_iter()
            .map(|(id, text, context, Json(stock), saved_at)| Version {
                id: VersionId(id),
                text,
                context,
                stock: stock.into_iter().map(Into::into).collect(),
                saved_at,
            })
            .collect())
    }
}

pub async fn insert_version(
    connection: &mut Connection,
    record: RecordId,
    version: &Version,
) -> Result<()> {
    let stock: Vec<StoredStock> = version.stock.iter().map(Into::into).collect();
    sqlx::query(
        "INSERT INTO record_versions (id, record_id, text, context, stock, saved_at)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(version.id.0)
    .bind(record.0)
    .bind(&version.text)
    .bind(&version.context)
    .bind(Json(stock))
    .bind(version.saved_at)
    .execute(connection)
    .await
    .map_err(failure)?;
    Ok(())
}
