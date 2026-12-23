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

/// The workspaces that an AI app may use.
#[derive(Clone, Debug)]
pub struct AppAccess(Vec<WorkspaceAccess>);

impl AppAccess {
    /// The app saves in the main workspace, unless it names another one.
    pub fn new(main: WorkspaceAccess, others: Vec<WorkspaceAccess>) -> Self {
        let mut all = vec![main];
        for access in others {
            if all.iter().all(|known| known.id() != access.id()) {
                all.push(access);
            }
        }
        Self(all)
    }

    pub fn main(&self) -> &WorkspaceAccess {
        &self.0[0]
    }

    /// The main one first.
    pub fn all(&self) -> &[WorkspaceAccess] {
        &self.0
    }

    pub(crate) fn others(&self) -> Vec<Workspace> {
        self.0[1..].iter().map(|access| access.workspace.clone()).collect()
    }
}
