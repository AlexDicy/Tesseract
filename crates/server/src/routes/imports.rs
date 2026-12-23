use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tesseract_core::WorkspaceId;
use tesseract_transfer::{Refusal, Transfers};
use utoipa::ToSchema;
use uuid::Uuid;

use super::extract::{Bytes, Json as Body, Path, Query};
use super::photos::{PartPosition, UploadProgress};
use crate::error::Result;
use crate::session::SignedIn;

/// A file from an export that is being uploaded or imported, or was imported
#[derive(Serialize, ToSchema)]
pub struct Import {
    id: Uuid,
    status: ImportStatus,
    file_name: String,
    /// In bytes
    size: u64,
    /// How many bytes have arrived, which is where the next part must start
    received: u64,
    /// Null until the file has been checked
    contents: Option<ImportContents>,
    progress: ImportProgress,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ImportStatus {
    Uploading,
    Checking,
    /// It is not an export, or it is damaged
    Unreadable,
    /// A newer version of Tesseract has made it
    NewerVersion,
    /// Choose what to import
    Ready,
    Importing,
    /// Something went wrong. What was imported until then stays, and it can be continued
    Stopped,
    Done,
}

#[derive(Serialize, ToSchema)]
pub struct ImportContents {
    workspaces: Vec<ImportWorkspace>,
    /// How many records cannot be imported
    refused_records: u64,
    /// The first 20 of them
    problems: Vec<ImportProblem>,
    /// Photos that records mention, but that are not in the file
    missing_photos: u64,
}

/// A workspace in the file
#[derive(Serialize, ToSchema)]
pub struct ImportWorkspace {
    id: Uuid,
    name: String,
    records: u64,
    photos: u64,
}

/// Why a record cannot be imported
#[derive(Serialize, ToSchema)]
pub struct ImportProblem {
    /// In `records.jsonl`, counted from 1
    line: u64,
    /// In English
    reason: String,
}

#[derive(Serialize, ToSchema)]
pub struct ImportProgress {
    /// How many records will be imported in total
    total: u64,
    added: u64,
    /// Records that you already have, in a workspace or in the trash. They stay as they are
    known: u64,
    /// Photos that could not be read
    refused_photos: u64,
}

#[derive(Deserialize, ToSchema)]
pub struct NewImport {
    /// A new UUID, version 7. The same id continues the upload
    id: Uuid,
    #[schema(max_length = 200)]
    file_name: String,
    /// In bytes
    size: u64,
}

#[derive(Deserialize, ToSchema)]
pub struct ImportDestinations {
    /// The other workspaces in the file are left out
    #[schema(min_items = 1)]
    workspaces: Vec<ImportDestination>,
}

#[derive(Deserialize, ToSchema)]
pub struct ImportDestination {
    /// A workspace in the file
    from_id: Uuid,
    /// One of your workspaces, or null for a new one with the same name
    to_id: Option<Uuid>,
}

#[derive(Deserialize)]
pub struct ImportPath {
    import_id: Uuid,
}

impl Import {
    fn new(import: tesseract_transfer::Import, received: u64) -> Self {
        let progress = ImportProgress {
            total: import.total(),
            added: import.progress.added,
            known: import.progress.known,
            refused_photos: import.progress.refused_photos,
        };
        Self {
            id: import.id,
            status: import.status.into(),
            file_name: import.file_name,
            size: import.size,
            received,
            contents: import.contents.map(Into::into),
            progress,
        }
    }

    /// After the upload.
    fn complete(import: tesseract_transfer::Import) -> Self {
        let size = import.size;
        Self::new(import, size)
    }
}

impl From<tesseract_transfer::ImportStatus> for ImportStatus {
    fn from(status: tesseract_transfer::ImportStatus) -> Self {
        use tesseract_transfer::ImportStatus as Status;
        match status {
            Status::Uploading => Self::Uploading,
            Status::Checking => Self::Checking,
            Status::Refused(Refusal::Unreadable) => Self::Unreadable,
            Status::Refused(Refusal::NewerVersion) => Self::NewerVersion,
            Status::Ready => Self::Ready,
            Status::Importing => Self::Importing,
            Status::Stopped => Self::Stopped,
            Status::Done => Self::Done,
        }
    }
}

impl From<tesseract_transfer::Contents> for ImportContents {
    fn from(contents: tesseract_transfer::Contents) -> Self {
        let workspaces = contents.workspaces.into_iter().map(|workspace| ImportWorkspace {
            id: workspace.id,
            name: workspace.name,
            records: workspace.records,
            photos: workspace.photos,
        });
        let problems = contents.problems.into_iter();
        let problems =
            problems.map(|problem| ImportProblem { line: problem.line, reason: problem.reason });
        Self {
            workspaces: workspaces.collect(),
            refused_records: contents.refused_records,
            problems: problems.collect(),
            missing_photos: contents.missing_photos,
        }
    }
}

/// See your import, or null if there is none
#[utoipa::path(get, path = "/api/import", tag = "exports and imports",
    responses((status = OK, body = Option<Import>)))]
pub async fn read(
    State(transfers): State<Transfers>,
    SignedIn(session): SignedIn,
) -> Result<Json<Option<Import>>> {
    let import = transfers.import(&session.user).await?;
    Ok(Json(import.map(|(import, received)| Import::new(import, received))))
}

/// Start to upload an export, or continue after the connection was lost
///
/// Replaces your earlier import, unless that is still being checked or imported.
#[utoipa::path(post, path = "/api/import", tag = "exports and imports",
    request_body = NewImport,
    responses((status = OK, body = Import)))]
pub async fn start(
    State(transfers): State<Transfers>,
    SignedIn(session): SignedIn,
    Body(NewImport { id, file_name, size }): Body<NewImport>,
) -> Result<Json<Import>> {
    let (import, received) = transfers.start_import(&session.user, id, &file_name, size).await?;
    Ok(Json(Import::new(import, received)))
}

/// Upload the next part of the file, up to 1 MB
///
/// A part that starts at the wrong position changes nothing. In any case, continue at the
/// position in the answer. The file is checked once everything has arrived.
#[utoipa::path(put, path = "/api/import/{import_id}/content", tag = "exports and imports",
    params(("import_id" = Uuid, Path), PartPosition),
    request_body(content = Vec<u8>, content_type = "application/octet-stream"),
    responses((status = OK, body = UploadProgress)))]
pub async fn receive(
    State(transfers): State<Transfers>,
    SignedIn(session): SignedIn,
    Path(ImportPath { import_id }): Path<ImportPath>,
    Query(PartPosition { offset }): Query<PartPosition>,
    Bytes(part): Bytes,
) -> Result<Json<UploadProgress>> {
    let received = transfers.receive_import(&session.user, import_id, offset, part.into()).await?;
    Ok(Json(UploadProgress { received }))
}

/// Import the file into workspaces
///
/// Continues in the background. Records that you already have stay as they are, so importing a file
/// twice adds nothing. Does nothing if it has already started.
#[utoipa::path(post, path = "/api/import/{import_id}/start", tag = "exports and imports",
    params(("import_id" = Uuid, Path)),
    request_body = ImportDestinations,
    responses((status = OK, body = Import)))]
pub async fn import(
    State(transfers): State<Transfers>,
    SignedIn(session): SignedIn,
    Path(ImportPath { import_id }): Path<ImportPath>,
    Body(ImportDestinations { workspaces }): Body<ImportDestinations>,
) -> Result<Json<Import>> {
    let workspaces = workspaces
        .into_iter()
        .map(|ImportDestination { from_id, to_id }| (WorkspaceId(from_id), to_id.map(WorkspaceId)));
    let workspaces = Vec::from_iter(workspaces);
    let import = transfers.import_into(&session.user, import_id, &workspaces).await?;
    Ok(Json(Import::complete(import)))
}

/// Continue an import that has stopped
#[utoipa::path(post, path = "/api/import/{import_id}/retry", tag = "exports and imports",
    params(("import_id" = Uuid, Path)),
    responses((status = OK, body = Import)))]
pub async fn retry(
    State(transfers): State<Transfers>,
    SignedIn(session): SignedIn,
    Path(ImportPath { import_id }): Path<ImportPath>,
) -> Result<Json<Import>> {
    Ok(Json(Import::complete(transfers.retry_import(&session.user, import_id)?)))
}

/// Delete the uploaded file, and stop importing it
///
/// What was imported until then stays.
#[utoipa::path(delete, path = "/api/import/{import_id}", tag = "exports and imports",
    params(("import_id" = Uuid, Path)),
    responses((status = NO_CONTENT, description = "Deleted")))]
pub async fn delete(
    State(transfers): State<Transfers>,
    SignedIn(session): SignedIn,
    Path(ImportPath { import_id }): Path<ImportPath>,
) -> Result<StatusCode> {
    transfers.delete_import(&session.user, import_id)?;
    Ok(StatusCode::NO_CONTENT)
}
