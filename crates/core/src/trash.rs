//! Deleted records, which can be restored for some time.

use time::{Duration, OffsetDateTime};

use crate::service::{ids, now};
use crate::{Error, Record, RecordId, RecordPosition, Result, Role, Tesseract, WorkspaceAccess};

const TRASH_AGE: Duration = Duration::days(30);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrashedRecord {
    pub record: Record,
    pub deleted_at: OffsetDateTime,
}

impl TrashedRecord {
    /// When it is deleted for good.
    pub fn expires_at(&self) -> OffsetDateTime {
        self.deleted_at + TRASH_AGE
    }

    pub fn position(&self) -> RecordPosition {
        RecordPosition { time: self.deleted_at, id: self.record.id }
    }
}

impl Tesseract {
    /// Moves a record to the trash, together with its photos.
    pub async fn delete(&self, access: &WorkspaceAccess, id: RecordId) -> Result<()> {
        access.require(Role::Editor)?;
        let deleted = self.storage.trash_record(access.id(), id, now()).await?;
        deleted.then_some(()).ok_or(Error::NotFound("record"))
    }

    /// What was deleted from the workspaces, last deleted first, starting after the given
    /// position. Leaves out workspaces in which the user may not restore anything.
    pub async fn trash(
        &self,
        accesses: &[WorkspaceAccess],
        after: Option<RecordPosition>,
        limit: u32,
    ) -> Result<Vec<TrashedRecord>> {
        let mut accesses = accesses.to_vec();
        accesses.retain(|access| access.role() >= Role::Editor);
        if accesses.is_empty() {
            return Ok(Vec::new());
        }
        self.storage.trashed_records(&ids(&accesses), after, limit).await
    }

    /// Can be repeated.
    pub async fn restore(&self, access: &WorkspaceAccess, id: RecordId) -> Result<Record> {
        access.require(Role::Editor)?;
        self.storage.restore_record(access.id(), id).await?;
        self.record(access, id).await
    }

    /// Only works for records in the trash.
    pub async fn delete_for_good(&self, access: &WorkspaceAccess, id: RecordId) -> Result<()> {
        access.require(Role::Editor)?;
        let deleted = self.storage.delete_trashed_record(access.id(), id).await?;
        deleted.then_some(()).ok_or(Error::NotFound("record"))
    }

    /// Deletes what has been in the trash for too long, and returns how many records there were.
    ///
    /// [`delete_unused_photos`](Self::delete_unused_photos) then finds their photos.
    pub async fn delete_expired_trash(&self) -> Result<u64> {
        self.storage.delete_records_trashed_before(now() - TRASH_AGE).await
    }
}
