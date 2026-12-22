use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tesseract_core::{Tesseract, WorkspaceId};
use utoipa::ToSchema;
use uuid::Uuid;

use super::extract::{InWorkspace, Json as Body, Path};
use crate::error::Result;
use crate::session::SignedIn;

/// A separate collection of records
#[derive(Serialize, ToSchema)]
pub struct Workspace {
    id: Uuid,
    name: String,
    /// What you may do in it
    role: Role,
}

/// A reader can only look, an editor can also change records, and an owner can also share
#[derive(Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Reader,
    Editor,
    Owner,
}

#[derive(Deserialize, ToSchema)]
pub struct NewWorkspace {
    /// A new UUID, version 7, so that a repeated request does not create a second workspace
    id: Uuid,
    #[schema(max_length = 64)]
    name: String,
}

/// Someone who can use a workspace
#[derive(Serialize, ToSchema)]
pub struct Member {
    user_name: String,
    role: Role,
}

#[derive(Deserialize, ToSchema)]
pub struct NewRole {
    role: Role,
}

#[derive(Deserialize)]
pub struct MemberPath {
    user_name: String,
}

impl From<tesseract_core::Role> for Role {
    fn from(role: tesseract_core::Role) -> Self {
        match role {
            tesseract_core::Role::Reader => Self::Reader,
            tesseract_core::Role::Editor => Self::Editor,
            tesseract_core::Role::Owner => Self::Owner,
        }
    }
}

impl From<Role> for tesseract_core::Role {
    fn from(role: Role) -> Self {
        match role {
            Role::Reader => Self::Reader,
            Role::Editor => Self::Editor,
            Role::Owner => Self::Owner,
        }
    }
}

impl From<tesseract_core::Membership> for Workspace {
    fn from(membership: tesseract_core::Membership) -> Self {
        let tesseract_core::Membership { workspace, role } = membership;
        Self { id: workspace.id.0, name: workspace.name, role: role.into() }
    }
}

/// List your workspaces, oldest first
///
/// Everyone starts with one.
#[utoipa::path(get, path = "/api/workspaces", tag = "workspaces",
    responses((status = OK, body = Vec<Workspace>)))]
pub async fn list(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
) -> Result<Json<Vec<Workspace>>> {
    let workspaces = tesseract.workspaces(&session.user).await?;
    Ok(Json(workspaces.into_iter().map(Into::into).collect()))
}

/// Create a workspace
///
/// Can be repeated with the same id, which returns the workspace that is already there.
#[utoipa::path(post, path = "/api/workspaces", tag = "workspaces",
    request_body = NewWorkspace,
    responses((status = OK, body = Workspace)))]
pub async fn create(
    State(tesseract): State<Tesseract>,
    SignedIn(session): SignedIn,
    Body(NewWorkspace { id, name }): Body<NewWorkspace>,
) -> Result<Json<Workspace>> {
    let workspace = tesseract.create_workspace(&session.user, WorkspaceId(id), &name).await?;
    Ok(Json(workspace.into()))
}

/// List who can use a workspace, by name
#[utoipa::path(get, path = "/api/workspaces/{workspace_id}/members", tag = "workspaces",
    params(("workspace_id" = Uuid, Path)),
    responses((status = OK, body = Vec<Member>)))]
pub async fn members(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
) -> Result<Json<Vec<Member>>> {
    let members = tesseract.members(&access).await?.into_iter();
    let members =
        members.map(|member| Member { user_name: member.user.name, role: member.role.into() });
    Ok(Json(members.collect()))
}

/// Share a workspace, or change someone's role
///
/// Only for owners. The role of another owner cannot be changed.
#[utoipa::path(put, path = "/api/workspaces/{workspace_id}/members/{user_name}",
    tag = "workspaces",
    params(("workspace_id" = Uuid, Path), ("user_name" = String, Path)),
    request_body = NewRole,
    responses((status = NO_CONTENT, description = "Shared")))]
pub async fn share(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(MemberPath { user_name }): Path<MemberPath>,
    Body(NewRole { role }): Body<NewRole>,
) -> Result<StatusCode> {
    let user = tesseract.user_by_name(&user_name).await?;
    tesseract.share_workspace(&access, &user, role.into()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Stop sharing a workspace with someone
///
/// Only for owners. An owner cannot be removed.
#[utoipa::path(delete, path = "/api/workspaces/{workspace_id}/members/{user_name}",
    tag = "workspaces",
    params(("workspace_id" = Uuid, Path), ("user_name" = String, Path)),
    responses((status = NO_CONTENT, description = "No longer shared")))]
pub async fn remove_member(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(MemberPath { user_name }): Path<MemberPath>,
) -> Result<StatusCode> {
    let user = tesseract.user_by_name(&user_name).await?;
    tesseract.remove_member(&access, &user).await?;
    Ok(StatusCode::NO_CONTENT)
}
