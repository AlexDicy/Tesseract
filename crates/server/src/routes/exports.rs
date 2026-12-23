use std::io::{self, Read, Seek, SeekFrom};

use axum::Json;
use axum::extract::State;
use axum::http::header::{
    ACCEPT_RANGES, CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE,
    ETAG, IF_RANGE, RANGE,
};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use futures_util::stream::try_unfold;
use serde::{Deserialize, Serialize};
use tesseract_core::WorkspaceId;
use tesseract_transfer::{Archive, ExportedWorkspace, Transfers};
use time::OffsetDateTime;
use tokio::task::spawn_blocking;
use utoipa::ToSchema;
use uuid::Uuid;

use super::extract::{Json as Body, Path};
use crate::error::{ApiError, Result};
use crate::session::SignedIn;

const CHUNK_BYTES: usize = 256 * 1024;

/// A ZIP file with everything in some workspaces
#[derive(Serialize, ToSchema)]
pub struct Export {
    id: Uuid,
    status: ExportStatus,
    workspace_ids: Vec<Uuid>,
    file_name: String,
    /// In bytes. 0 until it is ready
    size: u64,
    /// How many are in the file so far
    records: u64,
    photos: u64,
    /// Photos that are no longer on the server, so they are not in the file
    missing_photos: u64,
    /// When the server deletes it
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExportStatus {
    Preparing,
    Ready,
    Failed,
}

#[derive(Deserialize, ToSchema)]
pub struct NewExport {
    /// A new UUID, version 7, so that a repeated request does not start again
    id: Uuid,
    #[schema(min_items = 1)]
    workspace_ids: Vec<Uuid>,
}

#[derive(Deserialize)]
pub struct ExportPath {
    export_id: Uuid,
}

impl From<tesseract_transfer::Export> for Export {
    fn from(export: tesseract_transfer::Export) -> Self {
        Self {
            id: export.id,
            status: match export.status {
                tesseract_transfer::ExportStatus::Preparing => ExportStatus::Preparing,
                tesseract_transfer::ExportStatus::Ready => ExportStatus::Ready,
                tesseract_transfer::ExportStatus::Failed => ExportStatus::Failed,
            },
            workspace_ids: export.workspaces.iter().map(ExportedWorkspace::id).collect(),
            file_name: file_name(&export),
            size: export.size,
            records: export.records,
            photos: export.photos,
            missing_photos: export.missing_photos,
            expires_at: export.expires_at(),
        }
    }
}

fn file_name(export: &tesseract_transfer::Export) -> String {
    format!("tesseract-{}.zip", export.created_at.date())
}

/// See your export, or null if there is none
#[utoipa::path(get, path = "/api/export", tag = "exports and imports",
    responses((status = OK, body = Option<Export>)))]
pub async fn read(
    State(transfers): State<Transfers>,
    SignedIn(session): SignedIn,
) -> Json<Option<Export>> {
    Json(transfers.export(&session.user).map(Into::into))
}

/// Prepare a file with everything in some of your workspaces
///
/// Leaves out the trash. Replaces your earlier export. Ask for its status until it is ready.
#[utoipa::path(post, path = "/api/export", tag = "exports and imports",
    request_body = NewExport,
    responses((status = OK, body = Export)))]
pub async fn start(
    State(transfers): State<Transfers>,
    SignedIn(session): SignedIn,
    Body(NewExport { id, workspace_ids }): Body<NewExport>,
) -> Result<Json<Export>> {
    let workspaces = Vec::from_iter(workspace_ids.into_iter().map(WorkspaceId));
    Ok(Json(transfers.start_export(&session.user, id, &workspaces).await?.into()))
}

/// Delete an export before the server does
#[utoipa::path(delete, path = "/api/export/{export_id}", tag = "exports and imports",
    params(("export_id" = Uuid, Path)),
    responses((status = NO_CONTENT, description = "Deleted")))]
pub async fn delete(
    State(transfers): State<Transfers>,
    SignedIn(session): SignedIn,
    Path(ExportPath { export_id }): Path<ExportPath>,
) -> Result<StatusCode> {
    transfers.delete_export(&session.user, export_id)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Download the file
///
/// Continues an interrupted download if asked for a range, as browsers do.
#[utoipa::path(get, path = "/api/export/{export_id}/file", tag = "exports and imports",
    params(("export_id" = Uuid, Path)),
    responses(
        (status = OK, body = Vec<u8>, content_type = "application/zip"),
        (status = PARTIAL_CONTENT, body = Vec<u8>, content_type = "application/zip"),
        (status = RANGE_NOT_SATISFIABLE, description = "The range is not in the file")))]
pub async fn download(
    State(transfers): State<Transfers>,
    SignedIn(session): SignedIn,
    Path(ExportPath { export_id }): Path<ExportPath>,
    headers: HeaderMap,
) -> Result<Response> {
    let (export, archive) = transfers.open_export(&session.user, export_id).await?;
    let size = archive.size();
    // The file never changes.
    let tag = format!("\"{export_id}\"");
    let Ok(range) = requested_range(&headers, &tag, size) else {
        let range = format!("bytes */{size}");
        return Ok((StatusCode::RANGE_NOT_SATISFIABLE, [(CONTENT_RANGE, range)]).into_response());
    };
    let common = [
        (CONTENT_TYPE, "application/zip".to_owned()),
        (CONTENT_DISPOSITION, format!("attachment; filename=\"{}\"", file_name(&export))),
        (ACCEPT_RANGES, "bytes".to_owned()),
        (CACHE_CONTROL, "private, no-cache".to_owned()),
        (ETAG, tag),
    ];
    let (start, end) = range.unwrap_or((0, size - 1));
    let length = [(CONTENT_LENGTH, end - start + 1)];
    let body = body(archive, start, end - start + 1)?;
    Ok(match range {
        Some(_) => {
            let range = [(CONTENT_RANGE, format!("bytes {start}-{end}/{size}"))];
            (StatusCode::PARTIAL_CONTENT, common, length, range, body).into_response()
        }
        None => (common, length, body).into_response(),
    })
}

/// The first and last byte, or nothing for the whole file. Fails if they are not in the file.
fn requested_range(
    headers: &HeaderMap,
    tag: &str,
    size: u64,
) -> std::result::Result<Option<(u64, u64)>, ()> {
    if headers.get(IF_RANGE).is_some_and(|expected| expected != tag) {
        return Ok(None);
    }
    let range = headers.get(RANGE).and_then(|range| range.to_str().ok());
    let Some(Ok(range)) = range.map(http_range_header::parse_range_header) else {
        return Ok(None);
    };
    let ranges = range.validate(size).map_err(|_| ())?;
    // Whoever asks for several must also accept the whole file.
    let [range] = ranges.as_slice() else { return Ok(None) };
    Ok(Some((*range.start(), *range.end())))
}

fn body(mut archive: Archive, start: u64, size: u64) -> Result<axum::body::Body> {
    archive.seek(SeekFrom::Start(start)).map_err(|error| ApiError::Internal(error.into()))?;
    let chunks = try_unfold(archive.take(size), |mut rest| async {
        let read = spawn_blocking(move || {
            let mut chunk = Vec::with_capacity(CHUNK_BYTES);
            let count = (&mut rest).take(CHUNK_BYTES as u64).read_to_end(&mut chunk)?;
            io::Result::Ok((count > 0).then_some((chunk, rest)))
        });
        read.await.map_err(io::Error::other)?
    });
    Ok(axum::body::Body::from_stream(chunks))
}
