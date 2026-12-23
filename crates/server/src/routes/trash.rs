use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tesseract_core::{RecordId, Tesseract, TrashedRecord};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};

use super::extract::{InWorkspace, Path, Query};
use super::records::{Record, RecordPath, decode_position, encode_position, page_size};
use crate::error::Result;
use crate::session::SignedIn;

/// A deleted note or item, which can still be restored
#[derive(Serialize, ToSchema)]
pub struct DeletedRecord {
    #[serde(flatten)]
    record: Record,
    #[serde(with = "time::serde::rfc3339")]
    deleted_at: OffsetDateTime,
    /// When it is deleted for good
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

impl From<TrashedRecord> for DeletedRecord {
    fn from(trashed: TrashedRecord) -> Self {
        Self {
            deleted_at: trashed.deleted_at,
            expires_at: trashed.expires_at(),
            record: trashed.record.into(),
        }
    }
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PageRequest {
    /// `next` of the previous page
    after: Option<String>,
    /// 50 if left out
    #[param(minimum = 1, maximum = 100)]
    limit: Option<u32>,
}

#[derive(Serialize, ToSchema)]
pub struct TrashPage {
    records: Vec<DeletedRecord>,
    /// Pass this as `after` to get the next page. Null on the last page
    next: Option<String>,
}

/// List what was deleted in all of your workspaces, last deleted first
///
/// Leaves out workspaces in which you cannot change records.
#[utoipa::path(get, path = "/api/trash", tag = "trash",
    params(PageRequest),
    responses((status = OK, body = TrashPage)))]
pub async fn list(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
    Query(PageRequest { after, limit }): Query<PageRequest>,
) -> Result<Json<TrashPage>> {
    let after = after.as_deref().map(decode_position).transpose()?;
    let limit = page_size(limit);
    let accesses = tesseract.open_workspaces(&session.user).await?;
    // One more tells whether there is another page.
    let mut trashed = tesseract.trash(&accesses, after, limit + 1).await?;
    let has_more = trashed.len() > limit as usize;
    trashed.truncate(limit as usize);
    let last = trashed.last().filter(|_| has_more);
    let next = last.map(|trashed| encode_position(trashed.position()));
    Ok(Json(TrashPage { records: trashed.into_iter().map(Into::into).collect(), next }))
}

/// Restore a record with its photos
///
/// An item whose place was removed in the meantime is in an unknown place. Can be repeated.
#[utoipa::path(post, path = "/api/workspaces/{workspace_id}/trash/{record_id}/restore",
    tag = "trash",
    params(("workspace_id" = Uuid, Path), ("record_id" = Uuid, Path)),
    responses((status = OK, body = Record)))]
pub async fn restore(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(RecordPath { record_id }): Path<RecordPath>,
) -> Result<Json<Record>> {
    Ok(Json(tesseract.restore(&access, RecordId(record_id)).await?.into()))
}

/// Delete a record in the trash for good
#[utoipa::path(delete, path = "/api/workspaces/{workspace_id}/trash/{record_id}", tag = "trash",
    params(("workspace_id" = Uuid, Path), ("record_id" = Uuid, Path)),
    responses((status = NO_CONTENT, description = "Deleted")))]
pub async fn delete(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(RecordPath { record_id }): Path<RecordPath>,
) -> Result<StatusCode> {
    tesseract.delete_for_good(&access, RecordId(record_id)).await?;
    Ok(StatusCode::NO_CONTENT)
}
