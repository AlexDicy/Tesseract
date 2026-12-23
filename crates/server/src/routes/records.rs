use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tesseract_core::{
    PhotoId, PlaceId, RecordId, RecordPosition, SearchHit, Tesseract, WorkspaceAccess, WorkspaceId,
};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::extract::{InWorkspace, Json as Body, Path, Query};
use crate::error::{ApiError, Result};
use crate::session::SignedIn;

const MAX_PAGE: u32 = 100;
const DEFAULT_PAGE: u32 = 50;
const DEFAULT_HITS: u32 = 10;

/// A note, or an item if it has stock
#[derive(Serialize, ToSchema)]
pub struct Record {
    id: Uuid,
    workspace_id: Uuid,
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
            workspace_id: record.workspace.0,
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

#[derive(Deserialize, ToSchema)]
pub struct NewItem {
    name: String,
    /// 10 if left out
    #[schema(minimum = 1, maximum = 100)]
    limit: Option<u32>,
}

#[derive(Deserialize, ToSchema)]
pub struct NewNote {
    text: String,
    /// 10 if left out
    #[schema(minimum = 1, maximum = 100)]
    limit: Option<u32>,
}

/// When a record was last changed. Moving it to another workspace does not count
#[derive(Serialize, ToSchema)]
pub struct LastChange {
    id: Uuid,
    workspace_id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    updated_at: OffsetDateTime,
}

#[derive(Deserialize, ToSchema)]
pub struct RecordIds {
    #[schema(max_items = 100)]
    ids: Vec<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct Records {
    records: Vec<Record>,
}

/// Best first
#[derive(Serialize, ToSchema)]
pub struct SearchResult {
    records: Vec<Record>,
}

impl From<Vec<SearchHit>> for SearchResult {
    fn from(hits: Vec<SearchHit>) -> Self {
        Self { records: hits.into_iter().map(|hit| hit.record.into()).collect() }
    }
}

#[derive(Deserialize, ToSchema)]
pub struct Destination {
    workspace_id: Uuid,
}

#[derive(Deserialize)]
pub struct RecordPath {
    pub record_id: Uuid,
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
    let limit = page_size(limit);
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
///
/// What it said before is kept as a version.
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

/// Move a record to the trash
///
/// It can be restored for 30 days, and is then deleted for good.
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

/// Move a record to another workspace
///
/// Its photos move along. An item stays in the places with the same names, which are added to the
/// other workspace if it does not have them. The person must be able to change records in both.
/// Can be repeated.
#[utoipa::path(post, path = "/api/workspaces/{workspace_id}/records/{record_id}/move",
    tag = "records",
    params(("workspace_id" = Uuid, Path), ("record_id" = Uuid, Path)),
    request_body = Destination,
    responses((status = OK, body = Record)))]
pub async fn move_to(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
    InWorkspace(from): InWorkspace,
    Path(RecordPath { record_id }): Path<RecordPath>,
    Body(Destination { workspace_id }): Body<Destination>,
) -> Result<Json<Record>> {
    let to = tesseract.open_workspace(&session.user, WorkspaceId(workspace_id)).await?;
    Ok(Json(tesseract.move_record(&from, &to, RecordId(record_id)).await?.into()))
}

/// List when each record in your workspaces was last changed
///
/// To keep a copy of them on a device. In no particular order.
#[utoipa::path(get, path = "/api/records", tag = "records",
    responses((status = OK, body = Vec<LastChange>)))]
pub async fn last_changes(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
) -> Result<Json<Vec<LastChange>>> {
    let accesses = tesseract.open_workspaces(&session.user).await?;
    let changes = tesseract.last_changes(&accesses).await?.into_iter().map(|change| LastChange {
        id: change.record.0,
        workspace_id: change.workspace.0,
        updated_at: change.time,
    });
    Ok(Json(changes.collect()))
}

/// Read several records of any of your workspaces
///
/// Leaves out those that no longer exist. In no particular order.
#[utoipa::path(post, path = "/api/records", tag = "records",
    request_body = RecordIds,
    responses((status = OK, body = Records)))]
pub async fn read_several(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
    Body(RecordIds { ids }): Body<RecordIds>,
) -> Result<Json<Records>> {
    if ids.len() > MAX_PAGE as usize {
        return Err(ApiError::InvalidRequest("these are more than 100 records".to_owned()));
    }
    let accesses = tesseract.open_workspaces(&session.user).await?;
    let ids = Vec::from_iter(ids.into_iter().map(RecordId));
    let records = tesseract.records(&accesses, &ids).await?;
    Ok(Json(Records { records: records.into_iter().map(Into::into).collect() }))
}

/// Find records in all of your workspaces by meaning
///
/// There is always a best one, even if nothing answers the question. It is a POST request to
/// keep the question out of the logs of proxies.
#[utoipa::path(post, path = "/api/search", tag = "records",
    request_body = Question,
    responses((status = OK, body = SearchResult)))]
pub async fn search_all(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
    Body(question): Body<Question>,
) -> Result<Json<SearchResult>> {
    let accesses = tesseract.open_workspaces(&session.user).await?;
    find(&tesseract, &accesses, question).await
}

/// Find records in one workspace by meaning
#[utoipa::path(post, path = "/api/workspaces/{workspace_id}/search", tag = "records",
    params(("workspace_id" = Uuid, Path)),
    request_body = Question,
    responses((status = OK, body = SearchResult)))]
pub async fn search(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Body(question): Body<Question>,
) -> Result<Json<SearchResult>> {
    find(&tesseract, &[access], question).await
}

/// Find the items in all of your workspaces that are most like a new one
///
/// So that nobody saves the same thing twice. The best one may still be something else, so let the
/// person decide.
#[utoipa::path(post, path = "/api/similar-items", tag = "records",
    request_body = NewItem,
    responses((status = OK, body = SearchResult)))]
pub async fn similar_items(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
    Body(NewItem { name, limit }): Body<NewItem>,
) -> Result<Json<SearchResult>> {
    let accesses = tesseract.open_workspaces(&session.user).await?;
    Ok(Json(tesseract.similar_items(&accesses, &name, hit_limit(limit)).await?.into()))
}

/// Find the notes in all of your workspaces that may be about the same thing as a new one
///
/// So that an outdated note can be updated. Empty if all of them are clearly about something else.
#[utoipa::path(post, path = "/api/similar-notes", tag = "records",
    request_body = NewNote,
    responses((status = OK, body = SearchResult)))]
pub async fn similar_notes(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
    Body(NewNote { text, limit }): Body<NewNote>,
) -> Result<Json<SearchResult>> {
    let accesses = tesseract.open_workspaces(&session.user).await?;
    Ok(Json(tesseract.similar_notes(&accesses, &text, hit_limit(limit)).await?.into()))
}

async fn find(
    tesseract: &Tesseract,
    accesses: &[WorkspaceAccess],
    Question { question, limit }: Question,
) -> Result<Json<SearchResult>> {
    Ok(Json(tesseract.search(accesses, &question, hit_limit(limit)).await?.into()))
}

fn hit_limit(asked: Option<u32>) -> usize {
    asked.unwrap_or(DEFAULT_HITS).clamp(1, MAX_PAGE) as usize
}

pub fn page_size(asked: Option<u32>) -> u32 {
    asked.unwrap_or(DEFAULT_PAGE).clamp(1, MAX_PAGE)
}

pub fn encode_position(RecordPosition { time, id }: RecordPosition) -> String {
    format!("{}_{id}", time.unix_timestamp_nanos())
}

pub fn decode_position(text: &str) -> Result<RecordPosition> {
    let position = text.split_once('_').and_then(|(nanoseconds, id)| {
        let time = OffsetDateTime::from_unix_timestamp_nanos(nanoseconds.parse().ok()?);
        Some(RecordPosition { time: time.ok()?, id: id.parse().ok()? })
    });
    position.ok_or_else(|| ApiError::InvalidRequest("this is not the start of a page".to_owned()))
}
