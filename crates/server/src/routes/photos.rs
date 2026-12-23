use axum::Json;
use axum::extract::State;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::response::IntoResponse;
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use tesseract_core::{Checksum, PhotoId, Tesseract};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::extract::{Bytes, InWorkspace, Json as Body, Path, Query};
use crate::error::{ApiError, Result};

#[derive(Deserialize, ToSchema)]
pub struct NewPhoto {
    /// A new UUID, version 7. The same id continues the upload
    id: Uuid,
}

#[derive(Serialize, ToSchema)]
pub struct UploadProgress {
    /// How many bytes have arrived, which is where the next part must start
    pub received: u64,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PartPosition {
    /// The position of the part's first byte
    pub offset: u64,
}

#[derive(Deserialize, ToSchema)]
pub struct WholePhoto {
    /// The SHA-256 checksum of the photo, in base64url without padding
    sha256: String,
}

#[derive(Serialize, ToSchema)]
pub struct FinishedPhoto {
    /// The known place where the photo was taken, if the photo says where that was. Never one
    /// inside another place
    place_id: Option<Uuid>,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Appearance {
    #[param(inline)]
    size: PhotoSize,
}

/// The longer side has at most 320 pixels if small, and 1,600 if large
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PhotoSize {
    Small,
    Large,
}

impl From<PhotoSize> for tesseract_core::PhotoSize {
    fn from(size: PhotoSize) -> Self {
        match size {
            PhotoSize::Small => Self::Small,
            PhotoSize::Large => Self::Large,
        }
    }
}

#[derive(Deserialize)]
pub struct PhotoPath {
    photo_id: Uuid,
}

/// Start to upload a photo, or continue after the connection was lost
#[utoipa::path(post, path = "/api/workspaces/{workspace_id}/photos", tag = "photos",
    params(("workspace_id" = Uuid, Path)),
    request_body = NewPhoto,
    responses((status = OK, body = UploadProgress)))]
pub async fn start(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Body(NewPhoto { id }): Body<NewPhoto>,
) -> Result<Json<UploadProgress>> {
    let received = tesseract.start_photo(&access, PhotoId(id)).await?;
    Ok(Json(UploadProgress { received }))
}

/// Upload the next part of a photo, up to 1 MB
///
/// A part that starts at the wrong position changes nothing. In any case, continue at the
/// position in the answer.
#[utoipa::path(put, path = "/api/workspaces/{workspace_id}/photos/{photo_id}/content",
    tag = "photos",
    params(("workspace_id" = Uuid, Path), ("photo_id" = Uuid, Path), PartPosition),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"),
    responses((status = OK, body = UploadProgress)))]
pub async fn receive(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(PhotoPath { photo_id }): Path<PhotoPath>,
    Query(PartPosition { offset }): Query<PartPosition>,
    Bytes(part): Bytes,
) -> Result<Json<UploadProgress>> {
    let received = tesseract.receive_photo(&access, PhotoId(photo_id), offset, part.into()).await?;
    Ok(Json(UploadProgress { received }))
}

/// Finish an upload, after which a record can have the photo
///
/// Can be repeated. If the checksum is wrong, the upload starts over.
#[utoipa::path(post, path = "/api/workspaces/{workspace_id}/photos/{photo_id}/finish",
    tag = "photos",
    params(("workspace_id" = Uuid, Path), ("photo_id" = Uuid, Path)),
    request_body = WholePhoto,
    responses((status = OK, body = FinishedPhoto)))]
pub async fn finish(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(PhotoPath { photo_id }): Path<PhotoPath>,
    Body(WholePhoto { sha256 }): Body<WholePhoto>,
) -> Result<Json<FinishedPhoto>> {
    let checksum = BASE64_URL_SAFE_NO_PAD.decode(sha256).ok().and_then(|sum| sum.try_into().ok());
    let checksum = checksum
        .map(Checksum)
        .ok_or_else(|| ApiError::InvalidRequest("this is not a SHA-256 checksum".to_owned()))?;
    let place = tesseract.finish_photo(&access, PhotoId(photo_id), checksum).await?;
    Ok(Json(FinishedPhoto { place_id: place.map(|place| place.0) }))
}

/// Show a photo
///
/// These copies do not say where the photo was taken.
#[utoipa::path(get, path = "/api/workspaces/{workspace_id}/photos/{photo_id}", tag = "photos",
    params(("workspace_id" = Uuid, Path), ("photo_id" = Uuid, Path), Appearance),
    responses((status = OK, body = Vec<u8>, content_type = "image/jpeg")))]
pub async fn show(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(PhotoPath { photo_id }): Path<PhotoPath>,
    Query(Appearance { size }): Query<Appearance>,
) -> Result<impl IntoResponse> {
    let photo = tesseract.read_photo(&access, PhotoId(photo_id), size.into()).await?;
    // A photo never changes.
    let cache = "private, max-age=31536000, immutable";
    Ok(([(CONTENT_TYPE, "image/jpeg"), (CACHE_CONTROL, cache)], photo))
}
