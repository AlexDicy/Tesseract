//! Lets AI apps use some of a user's workspaces.

use time::{Duration, OffsetDateTime};

use crate::service::{now, valid_name};
use crate::{
    AccessTokenId, AppAccess, AppRights, ConnectedApp, Error, Result, Role, Tesseract, Token, User,
    Workspace, WorkspaceAccess,
};

/// Saves a write on every request.
const USE_UPDATE_INTERVAL: Duration = Duration::hours(1);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessToken {
    pub id: AccessTokenId,
    /// Chosen by the user, such as the app that uses it.
    pub name: String,
    /// Where the app saves, unless it names another one.
    pub workspace: Workspace,
    pub other_workspaces: Vec<Workspace>,
    pub rights: AppRights,
    pub created_at: OffsetDateTime,
    pub last_used_at: Option<OffsetDateTime>,
    /// Only if the app signed in by itself. Other tokens do not expire.
    pub app: Option<ConnectedApp>,
}

impl AccessToken {
    pub(crate) fn new(
        id: AccessTokenId,
        name: &str,
        access: &AppAccess,
        created_at: OffsetDateTime,
    ) -> Result<Self> {
        Ok(Self {
            id,
            name: valid_name(name)?,
            workspace: access.main().workspace().clone(),
            other_workspaces: access.others(),
            rights: access.rights(),
            created_at,
            last_used_at: None,
            app: None,
        })
    }
}

impl Tesseract {
    /// Repeating this with the same id after a lost answer replaces the secret, which nobody has
    /// seen.
    pub async fn create_access_token(
        &self,
        user: &User,
        access: &AppAccess,
        id: AccessTokenId,
        name: &str,
    ) -> Result<(Token, AccessToken)> {
        let token = Token::generate();
        let access_token = AccessToken::new(id, name, access, now())?;
        if self.storage.set_access_token(user.id, &token.hash(), &access_token).await? {
            Ok((token, access_token))
        } else {
            Err(Error::AlreadyExists("access token"))
        }
    }

    /// Newest first.
    pub async fn access_tokens(&self, user: &User) -> Result<Vec<AccessToken>> {
        self.storage.access_tokens(user.id).await
    }

    pub async fn set_app_rights(
        &self,
        user: &User,
        id: AccessTokenId,
        rights: AppRights,
    ) -> Result<()> {
        let changed = self.storage.set_app_rights(user.id, id, rights).await?;
        changed.then_some(()).ok_or(Error::NotFound("access token"))
    }

    pub async fn delete_access_token(&self, user: &User, id: AccessTokenId) -> Result<()> {
        let deleted = self.storage.delete_access_token(user.id, id).await?;
        deleted.then_some(()).ok_or(Error::NotFound("access token"))
    }

    /// Allows what the user may do in the workspaces, but never to manage them.
    pub async fn open_with_token(&self, token: &Token) -> Result<AppAccess> {
        let found = self.storage.access_token(&token.hash()).await?;
        let (user, access_token) = found.ok_or(Error::NotFound("access token"))?;
        let now = now();
        let app = access_token.app.as_ref();
        if app.is_some_and(|app| app.expires_at <= now) {
            return Err(Error::NotFound("access token"));
        }
        // A refresh needs to know whether its tokens have been used.
        let refreshed_at = app.map(|app| app.refreshed_at);
        if access_token.last_used_at.is_none_or(|used| {
            now - used > USE_UPDATE_INTERVAL || refreshed_at.is_some_and(|time| used < time)
        }) {
            self.storage.set_access_token_used(access_token.id, now).await?;
        }
        let rights = access_token.rights;
        let limit = if rights.read_only { Role::Reader } else { Role::Editor };
        let memberships = self.storage.memberships(user).await?;
        let open = |workspace: &Workspace| {
            let found = memberships.iter().find(|found| found.workspace.id == workspace.id)?;
            Some(WorkspaceAccess::new(found.workspace.clone(), found.role).limited_to(limit))
        };
        let main = open(&access_token.workspace).ok_or(Error::NotFound("access token"))?;
        let others = access_token.other_workspaces.iter().filter_map(open).collect();
        Ok(AppAccess::new(main, others, rights))
    }
}
