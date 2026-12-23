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

    pub(crate) fn require(&self, role: Role) -> Result<()> {
        if self.role >= role { Ok(()) } else { Err(Error::NotAllowed) }
    }
}
