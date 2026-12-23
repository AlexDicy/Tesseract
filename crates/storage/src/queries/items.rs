//! The stock and photos of records.

use std::collections::HashMap;

use sqlx::QueryBuilder;
use tesseract_core::{Error, PhotoId, PlaceId, Record, Result, Stock, WorkspaceId};
use uuid::Uuid;

use super::{Connection, Database, MAX_VALUES, Store, failure};

impl Store {
    /// Adds stock and photos to records that were read without them.
    pub(super) async fn complete(&self, mut records: Vec<Record>) -> Result<Vec<Record>> {
        let ids: Vec<Uuid> = records.iter().map(|record| record.id.0).collect();
        let mut stock: HashMap<Uuid, Vec<Stock>> = HashMap::new();
        let mut photos: HashMap<Uuid, Vec<PhotoId>> = HashMap::new();
        for ids in ids.chunks(MAX_VALUES) {
            let rows: Vec<(Uuid, Option<Uuid>, i64)> =
                of_records("SELECT record_id, place_id, count FROM stock", ids)
                    .build_query_as()
                    .fetch_all(&self.pool)
                    .await
                    .map_err(failure)?;
            for (record, place, count) in rows {
                let count = u32::try_from(count).map_err(Error::storage)?;
                stock.entry(record).or_default().push(Stock { count, place: place.map(PlaceId) });
            }
            let rows: Vec<(Uuid, Uuid)> = of_records("SELECT record_id, id FROM photos", ids)
                .build_query_as()
                .fetch_all(&self.pool)
                .await
                .map_err(failure)?;
            for (record, photo) in rows {
                photos.entry(record).or_default().push(PhotoId(photo));
            }
        }
        for record in &mut records {
            record.stock = stock.remove(&record.id.0).unwrap_or_default();
            record.photos = photos.remove(&record.id.0).unwrap_or_default();
        }
        Ok(records)
    }
}

fn of_records(select: &'static str, ids: &[Uuid]) -> QueryBuilder<Database> {
    let mut query = QueryBuilder::new(select);
    query.push(" WHERE record_id IN (");
    let mut list = query.separated(", ");
    for id in ids {
        list.push_bind(*id);
    }
    query.push(") ORDER BY position");
    query
}

/// Replaces the stock and photos that the record had before.
pub async fn set_stock_and_photos(
    connection: &mut Connection,
    workspace: WorkspaceId,
    record: &Record,
) -> Result<()> {
    for outdated in [
        "DELETE FROM stock WHERE record_id = $1",
        "UPDATE photos SET record_id = NULL, position = NULL WHERE record_id = $1",
    ] {
        sqlx::query(outdated).bind(record.id.0).execute(&mut *connection).await.map_err(failure)?;
    }
    for (position, stock) in (0_i64..).zip(&record.stock) {
        insert_stock(connection, workspace, record, position, stock).await?;
    }
    for (position, photo) in (0_i64..).zip(&record.photos) {
        let result = sqlx::query(
            "UPDATE photos SET record_id = $1, position = $2
             WHERE id = $3 AND workspace_id = $4 AND is_complete AND record_id IS NULL",
        )
        .bind(record.id.0)
        .bind(position)
        .bind(photo.0)
        .bind(workspace.0)
        .execute(&mut *connection)
        .await
        .map_err(failure)?;
        if result.rows_affected() == 0 {
            return Err(Error::NotFound("photo"));
        }
    }
    Ok(())
}

async fn insert_stock(
    connection: &mut Connection,
    workspace: WorkspaceId,
    record: &Record,
    position: i64,
    stock: &Stock,
) -> Result<()> {
    let query = match stock.place {
        Some(place) => sqlx::query(
            "INSERT INTO stock (record_id, position, count, place_id)
             SELECT $1, $2, $3, id FROM places WHERE id = $4 AND workspace_id = $5",
        )
        .bind(record.id.0)
        .bind(position)
        .bind(i64::from(stock.count))
        .bind(place.0)
        .bind(workspace.0),
        None => sqlx::query("INSERT INTO stock (record_id, position, count) VALUES ($1, $2, $3)")
            .bind(record.id.0)
            .bind(position)
            .bind(i64::from(stock.count)),
    };
    let result = query.execute(connection).await.map_err(failure)?;
    if result.rows_affected() == 0 { Err(Error::NotFound("place")) } else { Ok(()) }
}
