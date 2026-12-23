use axum::extract::{FromRef, FromRequest, FromRequestParts, Path as AxumPath, Request};
use axum::http::request::Parts;
use serde::Deserialize;
use tesseract_core::{AppAccess, AppRights, Tesseract, User, WorkspaceAccess, WorkspaceId};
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

/// The body as it is.
pub struct Bytes(pub axum::body::Bytes);

impl<S: Send + Sync> FromRequest<S> for Bytes {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self> {
        Ok(Self(axum::body::Bytes::from_request(request, state).await?))
    }
}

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

/// Lets an app use the workspace in the path, and others that the user named in the body.
pub async fn app_access(
    tesseract: &Tesseract,
    user: &User,
    main: WorkspaceAccess,
    others: Vec<Uuid>,
    rights: AppRights,
) -> Result<AppAccess> {
    let mut opened = Vec::with_capacity(others.len());
    for id in others {
        opened.push(tesseract.open_workspace(user, WorkspaceId(id)).await?);
    }
    Ok(AppAccess::new(main, opened, rights))
}
