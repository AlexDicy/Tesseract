use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tesseract_core::{PhotoId, PlaceId, RecordId, RecordPosition, Tesseract};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::extract::{InWorkspace, Json as Body, Path, Query};
use crate::error::{ApiError, Result};

const MAX_PAGE: u32 = 100;
const DEFAULT_PAGE: u32 = 50;
const DEFAULT_HITS: u32 = 10;

/// A note, or an item if it has stock
#[derive(Serialize, ToSchema)]
pub struct Record {
    id: Uuid,
    text: String,
    /// Extra words that help to find the record
    context: Option<String>,
    /// Empty for a note
    stock: Vec<Stock>,
    photo_ids: Vec<Uuid>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    updated_at: OffsetDateTime,
}

impl From<tesseract_core::Record> for Record {
    fn from(record: tesseract_core::Record) -> Self {
        Self {
            id: record.id.0,
            text: record.text,
            context: record.context,
            stock: record.stock.into_iter().map(Into::into).collect(),
            photo_ids: record.photos.into_iter().map(|photo| photo.0).collect(),
            created_at: record.created_at,
            updated_at: record.updated_at,
        }
    }
}

/// How many of an item are in one place
#[derive(Serialize, Deserialize, ToSchema)]
pub struct Stock {
    /// 0 if there are none left
    #[schema(maximum = 1_000_000)]
    count: u32,
    /// Null if it is unknown
    place_id: Option<Uuid>,
}

impl From<tesseract_core::Stock> for Stock {
    fn from(tesseract_core::Stock { count, place }: tesseract_core::Stock) -> Self {
        Self { count, place_id: place.map(|place| place.0) }
    }
}

#[derive(Deserialize, ToSchema)]
pub struct NewRecord {
    /// A new UUID, version 7, so that a repeated request does not save a second record
    id: Uuid,
    #[serde(flatten)]
    draft: Draft,
}

/// Text and context may have 6,000 characters together
#[derive(Deserialize, ToSchema)]
pub struct Draft {
    text: String,
    /// Extra words that help to find the record, such as what a tool is used for
    context: Option<String>,
    /// Makes the record an item. Each place can be there once
    #[serde(default)]
    #[schema(max_items = 50)]
    stock: Vec<Stock>,
    /// Photos whose upload has finished
    #[serde(default)]
    #[schema(max_items = 10)]
    photo_ids: Vec<Uuid>,
}

impl From<Draft> for tesseract_core::Draft {
    fn from(Draft { text, context, stock, photo_ids }: Draft) -> Self {
        let stock = stock.into_iter().map(|Stock { count, place_id }| tesseract_core::Stock {
            count,
            place: place_id.map(PlaceId),
        });
        let photos = photo_ids.into_iter().map(PhotoId);
        Self { text, context, stock: stock.collect(), photos: photos.collect() }
    }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PageRequest {
    /// Only the items in this place and in the places inside it
    place_id: Option<Uuid>,
    /// `next` of the previous page
    after: Option<String>,
    /// 50 if left out
    #[param(minimum = 1, maximum = 100)]
    limit: Option<u32>,
}

#[derive(Serialize, ToSchema)]
pub struct RecordPage {
    records: Vec<Record>,
    /// Pass this as `after` to get the next page. Null on the last page
    next: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct Question {
    /// In plain words
    question: String,
    /// 10 if left out
    #[schema(minimum = 1, maximum = 100)]
    limit: Option<u32>,
}

/// Best first
#[derive(Serialize, ToSchema)]
pub struct SearchResult {
    records: Vec<Record>,
}

#[derive(Deserialize)]
pub struct RecordPath {
    record_id: Uuid,
}

/// List records, newest first
#[utoipa::path(get, path = "/api/workspaces/{workspace_id}/records", tag = "records",
    params(("workspace_id" = Uuid, Path), PageRequest),
    responses((status = OK, body = RecordPage)))]
pub async fn list(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Query(PageRequest { place_id, after, limit }): Query<PageRequest>,
) -> Result<Json<RecordPage>> {
    let after = after.as_deref().map(decode_position).transpose()?;
    let limit = limit.unwrap_or(DEFAULT_PAGE).clamp(1, MAX_PAGE);
    // One more tells whether there is another page.
    let mut records = tesseract.recent(&access, place_id.map(PlaceId), after, limit + 1).await?;
    let has_more = records.len() > limit as usize;
    records.truncate(limit as usize);
    let last = records.last().filter(|_| has_more);
    let next = last.map(|record| encode_position(record.position()));
    Ok(Json(RecordPage { records: records.into_iter().map(Into::into).collect(), next }))
}

/// Save a record
///
/// Can be repeated with the same id, which returns the record that is already there.
#[utoipa::path(post, path = "/api/workspaces/{workspace_id}/records", tag = "records",
    params(("workspace_id" = Uuid, Path)),
    request_body = NewRecord,
    responses((status = OK, body = Record)))]
pub async fn save(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Body(NewRecord { id, draft }): Body<NewRecord>,
) -> Result<Json<Record>> {
    Ok(Json(tesseract.save(&access, RecordId(id), draft.into()).await?.into()))
}

/// Read a record
#[utoipa::path(get, path = "/api/workspaces/{workspace_id}/records/{record_id}", tag = "records",
    params(("workspace_id" = Uuid, Path), ("record_id" = Uuid, Path)),
    responses((status = OK, body = Record)))]
pub async fn read(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(RecordPath { record_id }): Path<RecordPath>,
) -> Result<Json<Record>> {
    Ok(Json(tesseract.record(&access, RecordId(record_id)).await?.into()))
}

/// Replace a record
#[utoipa::path(put, path = "/api/workspaces/{workspace_id}/records/{record_id}", tag = "records",
    params(("workspace_id" = Uuid, Path), ("record_id" = Uuid, Path)),
    request_body = Draft,
    responses((status = OK, body = Record)))]
pub async fn update(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(RecordPath { record_id }): Path<RecordPath>,
    Body(draft): Body<Draft>,
) -> Result<Json<Record>> {
    Ok(Json(tesseract.update(&access, RecordId(record_id), draft.into()).await?.into()))
}

/// Delete a record
#[utoipa::path(delete, path = "/api/workspaces/{workspace_id}/records/{record_id}",
    tag = "records",
    params(("workspace_id" = Uuid, Path), ("record_id" = Uuid, Path)),
    responses((status = NO_CONTENT, description = "Deleted")))]
pub async fn delete(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(RecordPath { record_id }): Path<RecordPath>,
) -> Result<StatusCode> {
    tesseract.delete(&access, RecordId(record_id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Find records by meaning
///
/// There is always a best one, even if nothing answers the question. It is a POST request to
/// keep the question out of the logs of proxies.
#[utoipa::path(post, path = "/api/workspaces/{workspace_id}/search", tag = "records",
    params(("workspace_id" = Uuid, Path)),
    request_body = Question,
    responses((status = OK, body = SearchResult)))]
pub async fn search(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Body(Question { question, limit }): Body<Question>,
) -> Result<Json<SearchResult>> {
    let limit = limit.unwrap_or(DEFAULT_HITS).clamp(1, MAX_PAGE);
    let hits = tesseract.search(&access, &question, limit as usize).await?;
    Ok(Json(SearchResult { records: hits.into_iter().map(|hit| hit.record.into()).collect() }))
}

fn encode_position(RecordPosition { created_at, id }: RecordPosition) -> String {
    format!("{}_{id}", created_at.unix_timestamp_nanos())
}

fn decode_position(text: &str) -> Result<RecordPosition> {
    let position = text.split_once('_').and_then(|(nanoseconds, id)| {
        let created_at = OffsetDateTime::from_unix_timestamp_nanos(nanoseconds.parse().ok()?);
        Some(RecordPosition { created_at: created_at.ok()?, id: id.parse().ok()? })
    });
    position.ok_or_else(|| ApiError::InvalidRequest("this is not the start of a page".to_owned()))
}
