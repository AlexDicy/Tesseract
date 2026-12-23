//! Photos arrive in parts, so that an upload can continue after the connection was lost.

use std::path::Path;

use async_trait::async_trait;
use time::Duration;

use crate::service::now;
use crate::{
    Error, FoundCode, Location, PhotoId, PlaceId, Result, Role, Tesseract, WorkspaceAccess,
};

pub const MAX_PHOTO_BYTES: u64 = 40 * 1024 * 1024;
/// Someone may still save the note or item that the photo was meant for.
const UNUSED_PHOTO_AGE: Duration = Duration::days(7);

/// A SHA-256 checksum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Checksum(pub [u8; 32]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhotoSize {
    /// For lists.
    Small,
    /// Fills a screen.
    Large,
    /// Small enough for AI apps, which limit how long an answer may be.
    ForApp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Photo {
    pub id: PhotoId,
    /// Whether the upload has finished.
    pub is_complete: bool,
}

/// Where the photos themselves are. The rest about them is in [`Storage`](crate::Storage).
#[async_trait]
pub trait PhotoFiles: Send + Sync {
    /// How many bytes of an upload have arrived.
    async fn received(&self, id: PhotoId) -> Result<u64>;
    /// Adds a part and returns how many bytes have arrived. Ignores a part that starts elsewhere
    /// than where the earlier ones end.
    async fn receive(&self, id: PhotoId, offset: u64, part: Vec<u8>) -> Result<u64>;
    /// Makes the smaller copies, which contain no location. Starts over if the checksum differs.
    async fn complete(&self, id: PhotoId, checksum: Checksum) -> Result<()>;
    /// Where the photo was taken, if the camera saved it.
    async fn location(&self, id: PhotoId) -> Result<Option<Location>>;
    /// Gets what is needed to read codes.
    async fn prepare_to_read(&self) -> Result<()>;
    /// The codes and serial numbers, most useful first.
    async fn codes(&self, id: PhotoId) -> Result<Vec<FoundCode>>;
    /// As JPEG.
    async fn read(&self, id: PhotoId, size: PhotoSize) -> Result<Vec<u8>>;
    /// Without a size, it is exactly what was uploaded. Takes no space where the disk allows two
    /// names for one file.
    async fn copy_to(&self, id: PhotoId, size: Option<PhotoSize>, path: &Path) -> Result<()>;
    /// Does nothing if there is no such photo.
    async fn delete(&self, id: PhotoId) -> Result<()>;
}

impl Tesseract {
    /// Starts an upload, or continues one with the same id. Returns how many bytes have arrived.
    pub async fn start_photo(&self, access: &WorkspaceAccess, id: PhotoId) -> Result<u64> {
        access.require(Role::Editor)?;
        if !self.storage.insert_photo(access.id(), id, now()).await? {
            self.storage.photo(access.id(), id).await?.ok_or(Error::AlreadyExists("photo"))?;
        }
        self.photos.received(id).await
    }

    /// Returns how many bytes have arrived, which is where the next part must start.
    pub async fn receive_photo(
        &self,
        access: &WorkspaceAccess,
        id: PhotoId,
        offset: u64,
        part: Vec<u8>,
    ) -> Result<u64> {
        access.require(Role::Editor)?;
        if offset.saturating_add(part.len() as u64) > MAX_PHOTO_BYTES {
            return Err(Error::Invalid("the photo is larger than 40 MB"));
        }
        self.photo(access, id).await?;
        self.photos.receive(id, offset, part).await
    }

    /// Returns the known house or other outermost place where the photo was taken. Can be
    /// repeated.
    pub async fn finish_photo(
        &self,
        access: &WorkspaceAccess,
        id: PhotoId,
        checksum: Checksum,
    ) -> Result<Option<PlaceId>> {
        access.require(Role::Editor)?;
        if !self.photo(access, id).await?.is_complete {
            self.photos.complete(id, checksum).await?;
            self.storage.set_photo_complete(id).await?;
            self.photo_arrived.notify_one();
        }
        match self.photos.location(id).await? {
            Some(location) => self.place_at(access, location).await,
            None => Ok(None),
        }
    }

    pub async fn read_photo(
        &self,
        access: &WorkspaceAccess,
        id: PhotoId,
        size: PhotoSize,
    ) -> Result<Vec<u8>> {
        if !self.photo(access, id).await?.is_complete {
            return Err(Error::NotFound("photo"));
        }
        self.photos.read(id, size).await
    }

    pub(crate) async fn photo(&self, access: &WorkspaceAccess, id: PhotoId) -> Result<Photo> {
        self.storage.photo(access.id(), id).await?.ok_or(Error::NotFound("photo"))
    }

    /// Deletes the photos that were uploaded more than a week ago and belong to no record, and
    /// returns how many there were.
    pub async fn delete_unused_photos(&self) -> Result<usize> {
        // The files go before the entries, so that an interrupted run can be repeated.
        let unused = self.storage.discard_unused_photos(now() - UNUSED_PHOTO_AGE).await?;
        for id in &unused {
            self.photos.delete(*id).await?;
            self.storage.delete_photo(*id).await?;
        }
        Ok(unused.len())
    }
}
