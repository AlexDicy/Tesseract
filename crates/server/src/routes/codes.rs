use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tesseract_core::{CodeId, RecordId, Tesseract};
use utoipa::ToSchema;
use uuid::Uuid;

use super::extract::{InWorkspace, Path};
use crate::error::Result;

/// A QR code, barcode or similar that was read from a photo
#[derive(Serialize, ToSchema)]
pub struct Code {
    id: Uuid,
    /// Such as "QR Code", "EAN-13" or "Serial number"
    format: String,
    text: String,
}

impl From<tesseract_core::Code> for Code {
    fn from(tesseract_core::Code { id, format, text }: tesseract_core::Code) -> Self {
        Self { id: id.0, format, text }
    }
}

#[derive(Serialize, ToSchema)]
pub struct Codes {
    codes: Vec<Code>,
}

#[derive(Deserialize)]
pub struct RecordPath {
    record_id: Uuid,
}

#[derive(Deserialize)]
pub struct CodePath {
    record_id: Uuid,
    code_id: Uuid,
}

/// List what was read from the photos of a record
///
/// Photos are read shortly after they arrive. Codes that contain a secret are left out.
#[utoipa::path(get, path = "/api/workspaces/{workspace_id}/records/{record_id}/codes",
    tag = "photos",
    params(("workspace_id" = Uuid, Path), ("record_id" = Uuid, Path)),
    responses((status = OK, body = Codes)))]
pub async fn list(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(RecordPath { record_id }): Path<RecordPath>,
) -> Result<Json<Codes>> {
    let id = RecordId(record_id);
    tesseract.record(&access, id).await?;
    let codes = tesseract.codes(&[access], &[id]).await?.remove(&id).unwrap_or_default();
    Ok(Json(Codes { codes: codes.into_iter().map(Into::into).collect() }))
}

/// Forget a code, so that the record is no longer found by it
#[utoipa::path(delete,
    path = "/api/workspaces/{workspace_id}/records/{record_id}/codes/{code_id}", tag = "photos",
    params(("workspace_id" = Uuid, Path), ("record_id" = Uuid, Path), ("code_id" = Uuid, Path)),
    responses((status = NO_CONTENT, description = "Forgotten")))]
pub async fn remove(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(CodePath { record_id, code_id }): Path<CodePath>,
) -> Result<StatusCode> {
    tesseract.remove_code(&access, RecordId(record_id), CodeId(code_id)).await?;
    Ok(StatusCode::NO_CONTENT)
}
