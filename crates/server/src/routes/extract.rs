use axum::extract::{FromRef, FromRequest, FromRequestParts, Path as AxumPath};
use axum::http::request::Parts;
use serde::Deserialize;
use tesseract_core::{WorkspaceAccess, WorkspaceId};
use uuid::Uuid;

use crate::App;
use crate::error::{ApiError, Result};
use crate::session::SignedIn;

#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(ApiError))]
pub struct Json<T>(pub T);

#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Path), rejection(ApiError))]
pub struct Path<T>(pub T);

#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(ApiError))]
pub struct Query<T>(pub T);

/// Requires a session of someone who may use the workspace in the path.
pub struct InWorkspace(pub WorkspaceAccess);

#[derive(Deserialize)]
struct WorkspacePath {
    workspace_id: Uuid,
}

impl<S> FromRequestParts<S> for InWorkspace
where
    App: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self> {
        let SignedIn(session) =
            <SignedIn as FromRequestParts<S>>::from_request_parts(parts, state).await?;
        let AxumPath(WorkspacePath { workspace_id }) =
            AxumPath::from_request_parts(parts, state).await?;
        let tesseract = App::from_ref(state).tesseract;
        Ok(Self(tesseract.open_workspace(&session.user, WorkspaceId(workspace_id)).await?))
    }
}
