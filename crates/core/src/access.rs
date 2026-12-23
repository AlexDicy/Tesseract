use crate::{Error, Result, Role, Workspace, WorkspaceId};

/// Proof that a user may use a workspace, which every action on records requires.
///
/// Only [`Tesseract::open_workspace`](crate::Tesseract::open_workspace) and
/// [`Tesseract::open_with_token`](crate::Tesseract::open_with_token) create one.
#[derive(Clone, Debug)]
pub struct WorkspaceAccess {
    workspace: Workspace,
    role: Role,
}

impl WorkspaceAccess {
    pub(crate) fn new(workspace: Workspace, role: Role) -> Self {
        Self { workspace, role }
    }

    pub fn workspace(&self) -> &Workspace {
        &self.workspace
    }

    pub fn role(&self) -> Role {
        self.role
    }

    pub(crate) fn id(&self) -> WorkspaceId {
        self.workspace.id
    }

    /// Allows no more than the given role.
    pub(crate) fn limited_to(self, role: Role) -> Self {
        Self { role: self.role.min(role), ..self }
    }

    pub(crate) fn require(&self, role: Role) -> Result<()> {
        if self.role >= role { Ok(()) } else { Err(Error::NotAllowed) }
    }
}

/// What the person lets an AI app do, besides searching.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppRights {
    pub read_only: bool,
    /// Of what is saved already. Has no effect if the app is read-only.
    pub can_change_texts: bool,
    pub can_see_photos: bool,
    /// To the trash and from it, and earlier versions. Has no effect if the app is read-only.
    pub can_delete_and_restore: bool,
    /// To another workspace that the app may use. Has no effect if the app is read-only.
    pub can_move: bool,
}

/// The workspaces that an AI app may use, and what it may do there.
#[derive(Clone, Debug)]
pub struct AppAccess {
    workspaces: Vec<WorkspaceAccess>,
    rights: AppRights,
}

impl AppAccess {
    /// The app saves in the main workspace, unless it names another one.
    pub fn new(main: WorkspaceAccess, others: Vec<WorkspaceAccess>, rights: AppRights) -> Self {
        let mut workspaces = vec![main];
        for access in others {
            if workspaces.iter().all(|known| known.id() != access.id()) {
                workspaces.push(access);
            }
        }
        Self { workspaces, rights }
    }

    pub fn rights(&self) -> AppRights {
        self.rights
    }

    pub fn main(&self) -> &WorkspaceAccess {
        &self.workspaces[0]
    }

    /// The main one first.
    pub fn all(&self) -> &[WorkspaceAccess] {
        &self.workspaces
    }

    pub(crate) fn others(&self) -> Vec<Workspace> {
        self.workspaces[1..].iter().map(|access| access.workspace.clone()).collect()
    }
}
