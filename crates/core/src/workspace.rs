//! Workspaces, and who may use them.

use crate::service::valid_name;
use crate::{
    Error, Member, Membership, Result, Role, Tesseract, User, Workspace, WorkspaceAccess,
    WorkspaceId,
};

impl Tesseract {
    /// Can be repeated with the same id, like [`save`](Self::save).
    pub async fn create_workspace(
        &self,
        owner: &User,
        id: WorkspaceId,
        name: &str,
    ) -> Result<Membership> {
        let workspace = Workspace { id, name: valid_name(name)? };
        if self.storage.create_workspace(&workspace, owner.id).await? {
            return Ok(Membership { workspace, role: Role::Owner });
        }
        self.membership(owner, id).await?.ok_or(Error::AlreadyExists("workspace"))
    }

    pub async fn workspaces(&self, user: &User) -> Result<Vec<Membership>> {
        self.storage.memberships(user.id).await
    }

    pub async fn open_workspace(&self, user: &User, id: WorkspaceId) -> Result<WorkspaceAccess> {
        self.membership(user, id)
            .await?
            .map(|membership| WorkspaceAccess::new(membership.workspace, membership.role))
            .ok_or(Error::NotFound("workspace"))
    }

    /// Every workspace that the user may use, oldest first.
    pub async fn open_workspaces(&self, user: &User) -> Result<Vec<WorkspaceAccess>> {
        let open = |Membership { workspace, role }| WorkspaceAccess::new(workspace, role);
        Ok(self.workspaces(user).await?.into_iter().map(open).collect())
    }

    async fn membership(&self, user: &User, id: WorkspaceId) -> Result<Option<Membership>> {
        let workspaces = self.workspaces(user).await?;
        Ok(workspaces.into_iter().find(|membership| membership.workspace.id == id))
    }

    pub async fn members(&self, access: &WorkspaceAccess) -> Result<Vec<Member>> {
        self.storage.members(access.id()).await
    }

    /// Also changes the role of someone who already has access.
    pub async fn share_workspace(
        &self,
        access: &WorkspaceAccess,
        user: &User,
        role: Role,
    ) -> Result<()> {
        access.require(Role::Owner)?;
        self.require_not_owner(access, user).await?;
        self.storage.set_role(access.id(), user.id, role).await
    }

    pub async fn remove_member(&self, access: &WorkspaceAccess, user: &User) -> Result<()> {
        access.require(Role::Owner)?;
        self.require_not_owner(access, user).await?;
        self.storage.remove_member(access.id(), user.id).await
    }

    /// Otherwise a workspace could be left without an owner.
    async fn require_not_owner(&self, access: &WorkspaceAccess, user: &User) -> Result<()> {
        match self.membership(user, access.id()).await? {
            Some(Membership { role: Role::Owner, .. }) => {
                Err(Error::Invalid("an owner cannot be changed or removed"))
            }
            _ => Ok(()),
        }
    }
}
