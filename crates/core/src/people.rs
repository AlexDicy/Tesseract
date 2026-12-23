//! Who has an account, and who may add others.

use time::OffsetDateTime;

use crate::service::{FIRST_WORKSPACE, now, valid_name};
use crate::{Error, Result, Tesseract, User, UserId, Workspace, WorkspaceId};

/// A user, as administrators see them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub user: User,
    /// May add people, and invite them again. Whoever has an invitation can sign in with it, so
    /// administrators must be trusted by everyone.
    pub is_administrator: bool,
    /// False until they have used their first invitation.
    pub can_sign_in: bool,
    /// Until when their unused invitation is valid.
    pub invited_until: Option<OffsetDateTime>,
}

impl Tesseract {
    /// Also creates a workspace for the user. The first user is an administrator.
    pub async fn create_user(&self, name: &str) -> Result<User> {
        self.create_user_with_id(UserId::generate(), name).await
    }

    /// Can be repeated with the same id and name, like [`save`](Self::save).
    pub async fn create_user_with_id(&self, id: UserId, name: &str) -> Result<User> {
        let user = User { id, name: valid_name(name)? };
        let workspace = Workspace { id: WorkspaceId::generate(), name: FIRST_WORKSPACE.to_owned() };
        match self.storage.create_user(&user, &workspace).await {
            Err(Error::AlreadyExists(_))
                if self.storage.user(id).await?.as_ref() == Some(&user) =>
            {
                Ok(user)
            }
            created => created.map(|()| user),
        }
    }

    pub async fn user(&self, id: UserId) -> Result<User> {
        self.storage.user(id).await?.ok_or(Error::NotFound("user"))
    }

    pub async fn user_by_name(&self, name: &str) -> Result<User> {
        self.storage.user_by_name(name.trim()).await?.ok_or(Error::NotFound("user"))
    }

    /// Everything else belongs to the user's id, so it stays.
    pub async fn rename_user(&self, user: &User, name: &str) -> Result<User> {
        let renamed = User { id: user.id, name: valid_name(name)? };
        self.storage.rename_user(&renamed).await?;
        Ok(renamed)
    }

    /// In order of their names.
    pub async fn people(&self) -> Result<Vec<Person>> {
        self.storage.people(now()).await
    }

    pub async fn is_administrator(&self, user: &User) -> Result<bool> {
        self.storage.is_administrator(user.id).await
    }

    pub async fn set_administrator(&self, user: &User, is_administrator: bool) -> Result<()> {
        self.storage.set_administrator(user.id, is_administrator).await
    }

    /// Takes back the invitation of someone who has never signed in, with their account.
    pub async fn withdraw_invitation(&self, user: &User) -> Result<()> {
        if self.storage.delete_unused_user(user.id).await? {
            Ok(())
        } else {
            Err(Error::Invalid("this person has already signed in, or has saved something"))
        }
    }
}
