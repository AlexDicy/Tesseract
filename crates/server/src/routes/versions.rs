use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use tesseract_core::{RecordId, Tesseract, VersionId};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::extract::{InWorkspace, Path};
use super::records::Record;
use crate::error::Result;

/// What a record said before it was changed
#[derive(Serialize, ToSchema)]
pub struct Version {
    id: Uuid,
    text: String,
    context: Option<String>,
    /// Empty for a note
    stock: Vec<PastStock>,
    /// When the record was saved like this
    #[serde(with = "time::serde::rfc3339")]
    saved_at: OffsetDateTime,
}

/// How many of an item were in one place
#[derive(Serialize, ToSchema)]
pub struct PastStock {
    count: u32,
    /// The names at that time, from the outermost place to this one. Null if it was unknown
    place: Option<Vec<String>>,
}

impl From<tesseract_core::Version> for Version {
    fn from(version: tesseract_core::Version) -> Self {
        let stock = version.stock.into_iter().map(|stock| PastStock {
            count: stock.count,
            place: stock.place.map(|place| place.path),
        });
        Self {
            id: version.id.0,
            text: version.text,
            context: version.context,
            stock: stock.collect(),
            saved_at: version.saved_at,
        }
    }
}

#[derive(Deserialize)]
pub struct VersionsPath {
    record_id: Uuid,
}

#[derive(Deserialize)]
pub struct VersionPath {
    record_id: Uuid,
    version_id: Uuid,
}

/// List the earlier versions of a record, newest first
///
/// They say nothing about photos.
#[utoipa::path(get, path = "/api/workspaces/{workspace_id}/records/{record_id}/versions",
    tag = "records",
    params(("workspace_id" = Uuid, Path), ("record_id" = Uuid, Path)),
    responses((status = OK, body = Vec<Version>)))]
pub async fn list(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(VersionsPath { record_id }): Path<VersionsPath>,
) -> Result<Json<Vec<Version>>> {
    let versions = tesseract.versions(&access, RecordId(record_id)).await?;
    Ok(Json(versions.into_iter().map(Into::into).collect()))
}

/// Change a record back to an earlier version
///
/// What it says now becomes a version as well, and its photos stay as they are. An item returns to
/// its places, which are added again if they were removed. Can be repeated.
#[utoipa::path(post,
    path = "/api/workspaces/{workspace_id}/records/{record_id}/versions/{version_id}/restore",
    tag = "records",
    params(("workspace_id" = Uuid, Path), ("record_id" = Uuid, Path), ("version_id" = Uuid, Path)),
    responses((status = OK, body = Record)))]
pub async fn restore(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(VersionPath { record_id, version_id }): Path<VersionPath>,
) -> Result<Json<Record>> {
    let version = VersionId(version_id);
    Ok(Json(tesseract.restore_version(&access, RecordId(record_id), version).await?.into()))
}
