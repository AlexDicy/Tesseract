use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use time::OffsetDateTime;

use crate::{
    AccessToken, AccessTokenId, AppRights, Code, CodeId, ConnectedApp, FoundCode, Invitation,
    Member, Membership, Person, Photo, PhotoId, Place, PlaceId, Record, RecordId, RecordPosition,
    Result, Role, Session, SessionId, SignIn, SignInId, TokenHash, TrashedRecord, User, UserId,
    Version, Workspace, WorkspaceId,
};

#[derive(Clone, Copy, Debug)]
pub struct Embedding<'a> {
    pub model: &'a str,
    pub vector: &'a [f32],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Similarity {
    pub record: RecordId,
    /// 1 for the same meaning, around 0 for unrelated.
    pub value: f32,
}

/// What a record is found by.
#[derive(Clone, Copy, Debug)]
pub struct SearchIndex<'a> {
    /// Distinct, in lower case and without accents.
    pub words: &'a [String],
    pub embedding: Embedding<'a>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WordMatch {
    pub word: String,
    pub record: RecordId,
}

/// Whether a copy of a record is up to date.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LastChange {
    pub record: RecordId,
    /// Moving a record does not count as a change.
    pub workspace: WorkspaceId,
    pub time: OffsetDateTime,
}

/// Access checks and ranking belong to the core, so that every database behaves the same.
///
/// Records in the trash do not exist for any function outside [`TrashStorage`], except where it
/// says so.
#[async_trait]
pub trait Storage:
    AccessTokenStorage
    + CodeStorage
    + PersonStorage
    + PhotoSearchStorage
    + PhotoStorage
    + PlaceStorage
    + SearchStorage
    + SignInStorage
    + TrashStorage
    + WorkspaceStorage
{
    /// Checks that the database answers.
    async fn ping(&self) -> Result<()>;

    /// Returns false, and changes nothing, if the id is taken. Fails if a place or complete photo
    /// is not in the workspace, or if the photo belongs to another record. Only an imported record
    /// has earlier versions.
    async fn insert_record(
        &self,
        workspace: WorkspaceId,
        record: &Record,
        versions: &[Version],
        index: SearchIndex<'_>,
    ) -> Result<bool>;
    /// Also keeps the version that is replaced, if there is one, and deletes vectors of other
    /// models, which no longer fit the text. Returns false, and changes nothing, if the record was
    /// changed after `last_change` or is no longer there.
    async fn update_record(
        &self,
        workspace: WorkspaceId,
        record: &Record,
        last_change: OffsetDateTime,
        replaced: Option<&Version>,
        index: SearchIndex<'_>,
    ) -> Result<bool>;
    /// Newest first.
    async fn versions(&self, record: RecordId) -> Result<Vec<Version>>;
    /// From any workspace, and also from the trash.
    async fn workspace_of(&self, record: RecordId) -> Result<Option<WorkspaceId>>;
    /// Gives the record its new workspace and stock, and takes its photos along. Returns false,
    /// and changes nothing, if the record was changed or is no longer there.
    async fn move_record(&self, from: WorkspaceId, record: &Record) -> Result<bool>;
    /// In any order, without the ids that are not in the workspaces.
    async fn records(&self, workspaces: &[WorkspaceId], ids: &[RecordId]) -> Result<Vec<Record>>;
    /// Newest first, starting after the given position. With places, only the items in them.
    async fn recent_records(
        &self,
        workspace: WorkspaceId,
        places: Option<&[PlaceId]>,
        after: Option<RecordPosition>,
        limit: u32,
    ) -> Result<Vec<Record>>;

    /// When each record was last changed, in any order.
    async fn last_changes(&self, workspaces: &[WorkspaceId]) -> Result<Vec<LastChange>>;
}

/// The words and vectors by which records are found.
#[async_trait]
pub trait SearchStorage: Send + Sync {
    async fn count_records(&self, workspaces: &[WorkspaceId]) -> Result<u64>;
    /// The records that have stock.
    async fn items(&self, workspaces: &[WorkspaceId]) -> Result<HashSet<RecordId>>;
    /// Leaves out records without a vector of the same model.
    async fn similarities(
        &self,
        workspaces: &[WorkspaceId],
        question: Embedding<'_>,
    ) -> Result<Vec<Similarity>>;
    /// The records that contain any of these words, once for each word.
    async fn word_matches(
        &self,
        workspaces: &[WorkspaceId],
        words: &[String],
    ) -> Result<Vec<WordMatch>>;

    /// From any workspace, and also from the trash, so that restored records can be found.
    async fn records_without_embedding(&self, model: &str, limit: u32) -> Result<Vec<Record>>;
    /// Does nothing if the record was changed or deleted in the meantime.
    async fn set_embedding(&self, record: &Record, embedding: Embedding<'_>) -> Result<()>;
    /// How many vectors there are of each model.
    async fn embedding_counts(&self) -> Result<HashMap<String, u64>>;
    /// Deletes the vectors of every model but this one.
    async fn delete_other_embeddings(&self, model: &str) -> Result<()>;
}

#[async_trait]
pub trait WorkspaceStorage: Send + Sync {
    /// Returns false, and changes nothing, if the id is taken.
    async fn create_workspace(&self, workspace: &Workspace, owner: UserId) -> Result<bool>;
    async fn memberships(&self, user: UserId) -> Result<Vec<Membership>>;
    /// In order of their names.
    async fn members(&self, workspace: WorkspaceId) -> Result<Vec<Member>>;
    async fn set_role(&self, workspace: WorkspaceId, user: UserId, role: Role) -> Result<()>;
    async fn remove_member(&self, workspace: WorkspaceId, user: UserId) -> Result<()>;
}

#[async_trait]
pub trait PersonStorage: Send + Sync {
    /// Creates a user as the owner of their first workspace. If there are no others, they become
    /// an administrator.
    async fn create_user(&self, user: &User, workspace: &Workspace) -> Result<()>;
    async fn user(&self, id: UserId) -> Result<Option<User>>;
    /// Ignores case.
    async fn user_by_name(&self, name: &str) -> Result<Option<User>>;
    /// Fails if someone else has the name, ignoring case.
    async fn rename_user(&self, user: &User) -> Result<()>;
    /// In order of their names. Leaves out invitations that have expired by now.
    async fn people(&self, now: OffsetDateTime) -> Result<Vec<Person>>;
    async fn is_administrator(&self, id: UserId) -> Result<bool>;
    async fn set_administrator(&self, id: UserId, is_administrator: bool) -> Result<()>;
    /// Also deletes the workspaces that would be left without an owner. Returns false, and
    /// changes nothing, if the user has a way to sign in or one of these workspaces is in use.
    async fn delete_unused_user(&self, id: UserId) -> Result<bool>;
}

#[async_trait]
pub trait PlaceStorage: Send + Sync {
    /// In order of their names.
    async fn places(&self, workspace: WorkspaceId) -> Result<Vec<Place>>;
    /// Returns false, and changes nothing, if the id is taken. Fails if there is a place with the
    /// same name next to it, ignoring case.
    async fn insert_place(&self, workspace: WorkspaceId, place: &Place) -> Result<bool>;
    /// Fails like `insert_place`, and if the place would be inside itself. Returns false if there
    /// is no such place.
    async fn update_place(&self, workspace: WorkspaceId, place: &Place) -> Result<bool>;
    /// Fails if something is in it. For items in the trash, the place becomes unknown instead.
    /// Returns false if there is no such place.
    async fn delete_place(&self, workspace: WorkspaceId, id: PlaceId) -> Result<bool>;
    /// The items that are directly in one of these places, once for each place.
    async fn records_in_places(
        &self,
        workspace: WorkspaceId,
        places: &[PlaceId],
    ) -> Result<Vec<(PlaceId, RecordId)>>;
}

#[async_trait]
pub trait TrashStorage: Send + Sync {
    /// Moves a record to the trash with everything that belongs to it. Returns false if there is
    /// no such record.
    async fn trash_record(
        &self,
        workspace: WorkspaceId,
        record: RecordId,
        now: OffsetDateTime,
    ) -> Result<bool>;
    /// Does nothing if the record is not in the trash.
    async fn restore_record(&self, workspace: WorkspaceId, record: RecordId) -> Result<()>;
    /// Last deleted first, starting after the given position.
    async fn trashed_records(
        &self,
        workspaces: &[WorkspaceId],
        after: Option<RecordPosition>,
        limit: u32,
    ) -> Result<Vec<TrashedRecord>>;
    /// Returns false if the record is not in the trash.
    async fn delete_trashed_record(&self, workspace: WorkspaceId, record: RecordId)
    -> Result<bool>;
    /// From any workspace. Returns how many there were.
    async fn delete_records_trashed_before(&self, time: OffsetDateTime) -> Result<u64>;
}

/// The files are in [`PhotoFiles`](crate::PhotoFiles).
#[async_trait]
pub trait PhotoStorage: Send + Sync {
    /// Returns false, and changes nothing, if the id is taken.
    async fn insert_photo(
        &self,
        workspace: WorkspaceId,
        id: PhotoId,
        created_at: OffsetDateTime,
    ) -> Result<bool>;
    async fn photo(&self, workspace: WorkspaceId, id: PhotoId) -> Result<Option<Photo>>;
    async fn set_photo_complete(&self, id: PhotoId) -> Result<()>;
    /// Finds photos from before the given time that belong to no record, and marks them as
    /// incomplete, so that no record can use them any more.
    async fn discard_unused_photos(&self, before: OffsetDateTime) -> Result<Vec<PhotoId>>;
    async fn delete_photo(&self, id: PhotoId) -> Result<()>;
}

/// What was read from photos. It belongs to the photo, and through it to a record.
#[async_trait]
pub trait CodeStorage: Send + Sync {
    /// Complete photos that were not read yet, and were tried fewer times than this. Newest first.
    async fn unread_photos(&self, max_attempts: u32) -> Result<Vec<PhotoId>>;
    async fn count_read_attempt(&self, photo: PhotoId) -> Result<()>;
    /// Also marks the photo as read. Does nothing if it already was, or was deleted.
    async fn set_codes(&self, photo: PhotoId, codes: &[Code]) -> Result<()>;
    /// In the order of the photos of each record.
    async fn codes(
        &self,
        workspaces: &[WorkspaceId],
        records: &[RecordId],
    ) -> Result<Vec<(RecordId, Code)>>;
    /// From any workspace. Leaves out photos that were not read yet.
    async fn codes_by_photo(&self, photos: &[PhotoId]) -> Result<HashMap<PhotoId, Vec<FoundCode>>>;
    /// Also deletes codes with the same text from the other photos of the record. Returns false if
    /// there is no such code.
    async fn delete_code(
        &self,
        workspace: WorkspaceId,
        record: RecordId,
        code: CodeId,
    ) -> Result<bool>;
    /// The records with a code that contains any of these folded parts, for each code and part.
    async fn code_matches(
        &self,
        workspaces: &[WorkspaceId],
        parts: &[String],
    ) -> Result<Vec<WordMatch>>;
}

/// Vectors of what is visible in photos. Each belongs to a photo, and through it to a record.
#[async_trait]
pub trait PhotoSearchStorage: Send + Sync {
    /// Complete photos without a vector of this model that were tried fewer times than this.
    /// Newest first.
    async fn photos_without_embedding(
        &self,
        model: &str,
        max_attempts: u32,
        limit: u32,
    ) -> Result<Vec<PhotoId>>;
    async fn count_embedding_attempt(&self, photo: PhotoId) -> Result<()>;
    /// Replaces the vector of another model. Does nothing if the photo was deleted.
    async fn set_photo_embedding(&self, photo: PhotoId, embedding: Embedding<'_>) -> Result<()>;
    /// In any workspace.
    async fn has_photo_embeddings(&self, model: &str) -> Result<bool>;
    /// Each record once, with its most similar photo.
    async fn photo_similarities(
        &self,
        workspaces: &[WorkspaceId],
        question: Embedding<'_>,
    ) -> Result<Vec<Similarity>>;
}

/// Functions that take the current time ignore everything that has expired by then.
#[async_trait]
pub trait SignInStorage: Send + Sync {
    /// Replaces the user's earlier invitation.
    async fn set_invitation(&self, token: &TokenHash, invitation: &Invitation) -> Result<()>;
    async fn invitation(
        &self,
        token: &TokenHash,
        now: OffsetDateTime,
    ) -> Result<Option<Invitation>>;

    /// Deletes the invitation, and adds nothing if it is no longer valid.
    async fn insert_sign_in(
        &self,
        user: UserId,
        sign_in: &SignIn,
        invitation: Option<&TokenHash>,
    ) -> Result<()>;
    /// Oldest first.
    async fn sign_ins(&self, user: UserId) -> Result<Vec<SignIn>>;
    async fn sign_in_by_passkey(&self, credential_id: &str) -> Result<Option<(User, SignIn)>>;
    async fn sign_in_by_account(
        &self,
        issuer: &str,
        subject: &str,
    ) -> Result<Option<(User, SignIn)>>;
    /// Also ends the sessions that were started with it. Returns false if nothing was deleted.
    async fn delete_sign_in_unless_last(&self, user: UserId, id: SignInId) -> Result<bool>;

    /// Also updates when the way to sign in was used and its credential, and deletes sessions
    /// that have expired.
    async fn insert_session(
        &self,
        token: &TokenHash,
        session: &Session,
        sign_in: &SignIn,
    ) -> Result<()>;
    async fn session(&self, token: &TokenHash, now: OffsetDateTime) -> Result<Option<Session>>;
    /// Last used first.
    async fn sessions(&self, user: &User, now: OffsetDateTime) -> Result<Vec<Session>>;
    /// Stores when the session was last used and when it expires.
    async fn extend_session(&self, session: &Session) -> Result<()>;
    /// Returns false if there is no such session.
    async fn delete_session(&self, user: UserId, id: SessionId) -> Result<bool>;
}

/// When someone loses a workspace, their apps lose it too, and tokens that save there are deleted.
#[async_trait]
pub trait AccessTokenStorage: Send + Sync {
    /// Replaces the user's token with the same id. Returns false, and changes nothing, if the id
    /// belongs to someone else.
    async fn set_access_token(
        &self,
        user: UserId,
        hash: &TokenHash,
        token: &AccessToken,
    ) -> Result<bool>;
    /// Newest first.
    async fn access_tokens(&self, user: UserId) -> Result<Vec<AccessToken>>;
    /// With the user it belongs to.
    async fn access_token(&self, hash: &TokenHash) -> Result<Option<(UserId, AccessToken)>>;
    /// Finds the current and the previous refresh token of an app.
    async fn access_token_by_refresh(
        &self,
        refresh: &TokenHash,
    ) -> Result<Option<(UserId, AccessToken)>>;
    /// Returns false, and changes nothing, if the previous refresh token is neither the current
    /// one nor the one before.
    async fn refresh_access_token(
        &self,
        id: AccessTokenId,
        hash: &TokenHash,
        app: &ConnectedApp,
    ) -> Result<bool>;
    async fn set_access_token_used(&self, id: AccessTokenId, now: OffsetDateTime) -> Result<()>;
    /// Returns false if there is no such token.
    async fn set_app_rights(
        &self,
        user: UserId,
        id: AccessTokenId,
        rights: AppRights,
    ) -> Result<bool>;
    /// Returns false if there is no such token.
    async fn delete_access_token(&self, user: UserId, id: AccessTokenId) -> Result<bool>;
}
