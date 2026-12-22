use std::collections::HashSet;

use async_trait::async_trait;

use crate::{Membership, Record, RecordId, Result, Role, User, UserId, Workspace, WorkspaceId};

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

/// Access checks and ranking belong to the core, so that every database behaves the same.
#[async_trait]
pub trait Storage: Send + Sync {
    /// Creates a user as the owner of their first workspace.
    async fn create_user(&self, user: &User, workspace: &Workspace) -> Result<()>;
    async fn user_by_name(&self, name: &str) -> Result<Option<User>>;

    async fn create_workspace(&self, workspace: &Workspace, owner: UserId) -> Result<()>;
    async fn memberships(&self, user: UserId) -> Result<Vec<Membership>>;
    async fn set_role(&self, workspace: WorkspaceId, user: UserId, role: Role) -> Result<()>;

    async fn insert_record(
        &self,
        workspace: WorkspaceId,
        record: &Record,
        embedding: Embedding<'_>,
    ) -> Result<()>;
    /// Returns false if there is no such record.
    async fn update_record(
        &self,
        workspace: WorkspaceId,
        record: &Record,
        embedding: Embedding<'_>,
    ) -> Result<bool>;
    /// Returns false if there is no such record.
    async fn delete_record(&self, workspace: WorkspaceId, record: RecordId) -> Result<bool>;
    /// In any order, without the ids that are not in the workspace.
    async fn records(&self, workspace: WorkspaceId, ids: &[RecordId]) -> Result<Vec<Record>>;
    /// Newest first.
    async fn recent_records(&self, workspace: WorkspaceId, limit: u32) -> Result<Vec<Record>>;

    async fn count_records(&self, workspace: WorkspaceId) -> Result<u64>;
    /// Leaves out records without a vector of the same model.
    async fn similarities(
        &self,
        workspace: WorkspaceId,
        question: Embedding<'_>,
    ) -> Result<Vec<Similarity>>;
    /// For each word, the records that contain it, ignoring case and accents.
    async fn records_with_words(
        &self,
        workspace: WorkspaceId,
        words: &[String],
    ) -> Result<Vec<HashSet<RecordId>>>;

    /// From any workspace.
    async fn records_without_embedding(&self, model: &str, limit: u32) -> Result<Vec<Record>>;
    /// Does nothing if the record is gone.
    async fn set_embedding(&self, record: RecordId, embedding: Embedding<'_>) -> Result<()>;
}
