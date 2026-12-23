//! [`PhotoFiles`] in a folder, with a subfolder for each photo.

mod codes;
mod copies;
mod location;

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, BufReader, ErrorKind, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use sha2::{Digest, Sha256};
use tesseract_core::{
    Checksum, Error, FoundCode, Location, PhotoFiles, PhotoId, PhotoSize, Pixels, Result,
    TextReader,
};
use tokio::task::spawn_blocking;

/// Exactly what was uploaded, with everything that the camera saved.
const ORIGINAL: &str = "original";
const UPLOAD: &str = "upload";
const SMALL: &str = "small.jpg";
const LARGE: &str = "large.jpg";

#[derive(Clone)]
pub struct PhotoFolder {
    path: PathBuf,
    /// A photo needs up to 350 MB while it is decoded, so only one is handled at a time.
    decoding: Arc<Mutex<()>>,
    text_reader: Arc<dyn TextReader>,
}

impl PhotoFolder {
    pub fn new(path: PathBuf, text_reader: Arc<dyn TextReader>) -> Self {
        Self { path, decoding: Arc::default(), text_reader }
    }

    async fn run<T: Send + 'static>(
        &self,
        id: PhotoId,
        work: impl FnOnce(&Self, &Path) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let folder = self.clone();
        let path = self.path.join(id.to_string());
        spawn_blocking(move || work(&folder, &path)).await.map_err(Error::storage)?
    }

    fn one_at_a_time(&self) -> MutexGuard<'_, ()> {
        self.decoding.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn complete_in(&self, folder: &Path, expected: Checksum) -> Result<()> {
        let upload = folder.join(UPLOAD);
        if !upload.exists() && folder.join(ORIGINAL).exists() {
            return Ok(());
        }
        let photo = fs::read(&upload).map_err(Error::storage)?;
        if Sha256::digest(&photo)[..] != expected.0 {
            fs::remove_file(&upload).map_err(Error::storage)?;
            return Err(Error::Invalid("the photo arrived damaged; send it again"));
        }
        let copies = {
            let _one_at_a_time = self.one_at_a_time();
            copies::make(&photo)?
        };
        let save = || {
            write(&folder.join(SMALL), &copies.small)?;
            write(&folder.join(LARGE), &copies.large)?;
            File::open(&upload)?.sync_all()?;
            fs::rename(&upload, folder.join(ORIGINAL))?;
            File::open(folder)?.sync_all()
        };
        save().map_err(Error::storage)
    }
}

#[async_trait]
impl PhotoFiles for PhotoFolder {
    async fn received(&self, id: PhotoId) -> Result<u64> {
        self.run(id, |_, folder| received_in(folder).map_err(Error::storage)).await
    }

    async fn receive(&self, id: PhotoId, offset: u64, part: Vec<u8>) -> Result<u64> {
        self.run(id, move |_, folder| receive_in(folder, offset, &part).map_err(Error::storage))
            .await
    }

    async fn complete(&self, id: PhotoId, checksum: Checksum) -> Result<()> {
        self.run(id, move |photos, folder| photos.complete_in(folder, checksum)).await
    }

    async fn location(&self, id: PhotoId) -> Result<Option<Location>> {
        self.run(id, |_, folder| {
            let photo = File::open(folder.join(ORIGINAL)).map_err(Error::storage)?;
            Ok(location::read(BufReader::new(photo)))
        })
        .await
    }

    async fn prepare_to_read(&self) -> Result<()> {
        let text_reader = Arc::clone(&self.text_reader);
        spawn_blocking(move || text_reader.prepare()).await.map_err(Error::storage)?
    }

    async fn codes(&self, id: PhotoId) -> Result<Vec<FoundCode>> {
        self.run(id, |photos, folder| {
            let photo = fs::read(folder.join(ORIGINAL)).map_err(Error::storage)?;
            let (mut codes, photo) = {
                let _one_at_a_time = photos.one_at_a_time();
                codes::read(&photo)?
            };
            let (width, height) = photo.dimensions();
            let lines = photos.text_reader.read(Pixels { width, height, values: &photo })?;
            codes::add_serial_numbers(&mut codes, &lines);
            Ok(codes)
        })
        .await
    }

    async fn read(&self, id: PhotoId, size: PhotoSize) -> Result<Vec<u8>> {
        self.run(id, move |_, folder| {
            let photo = fs::read(folder.join(name(size))).map_err(reading_failure)?;
            if size == PhotoSize::ForApp { copies::make_for_app(&photo) } else { Ok(photo) }
        })
        .await
    }

    async fn copy_to(&self, id: PhotoId, size: Option<PhotoSize>, path: &Path) -> Result<()> {
        let path = path.to_owned();
        self.run(id, move |_, folder| {
            let photo = folder.join(size.map_or(ORIGINAL, name));
            // Copying over an earlier link would empty the photo itself.
            _ = fs::remove_file(&path);
            fs::hard_link(&photo, &path)
                .or_else(|_| fs::copy(&photo, &path).map(|_| ()))
                .map_err(reading_failure)
        })
        .await
    }

    async fn delete(&self, id: PhotoId) -> Result<()> {
        self.run(id, |_, folder| match fs::remove_dir_all(folder) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(Error::storage(error)),
            _ => Ok(()),
        })
        .await
    }
}

fn name(size: PhotoSize) -> &'static str {
    match size {
        PhotoSize::Small => SMALL,
        PhotoSize::Large | PhotoSize::ForApp => LARGE,
    }
}

fn reading_failure(error: io::Error) -> Error {
    match error.kind() {
        // Such as after restoring a backup of only the database.
        ErrorKind::NotFound => Error::NotFound("photo"),
        _ => Error::storage(error),
    }
}

fn receive_in(folder: &Path, offset: u64, part: &[u8]) -> io::Result<u64> {
    let received = received_in(folder)?;
    if offset != received {
        return Ok(received);
    }
    create_private_dir(folder)?;
    // A repeated part may arrive together with the first attempt. Both write the same bytes to the
    // same position, which would go wrong when appending.
    let mut file =
        OpenOptions::new().create(true).write(true).truncate(false).open(folder.join(UPLOAD))?;
    file.seek(SeekFrom::Start(offset))?;
    file.write_all(part)?;
    Ok(offset + part.len() as u64)
}

/// Everything, if the upload has finished.
fn received_in(folder: &Path) -> io::Result<u64> {
    for name in [ORIGINAL, UPLOAD] {
        match fs::metadata(folder.join(name)) {
            Ok(file) => return Ok(file.len()),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(0)
}

fn write(path: &Path, content: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(content)?;
    file.sync_all()
}

/// Other accounts on the machine cannot look inside.
fn create_private_dir(path: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;
    use tesseract_core::TextLine;

    use super::*;

    struct ReadsNothing;

    impl TextReader for ReadsNothing {
        fn prepare(&self) -> Result<()> {
            Ok(())
        }

        fn read(&self, _: Pixels<'_>) -> Result<Vec<TextLine>> {
            Ok(Vec::new())
        }
    }

    fn photos() -> (TempDir, PhotoFolder) {
        let directory = tempfile::tempdir().unwrap();
        let photos = PhotoFolder::new(directory.path().join("photos"), Arc::new(ReadsNothing));
        (directory, photos)
    }

    fn checksum(photo: &[u8]) -> Checksum {
        Checksum(Sha256::digest(photo).into())
    }

    #[tokio::test]
    async fn an_upload_continues_where_it_stopped() {
        let (_directory, photos) = photos();
        let id = PhotoId::generate();
        let photo = copies::tests::jpeg(40, 20);
        let (first, second) = photo.split_at(100);

        assert_eq!(photos.received(id).await.unwrap(), 0);
        assert_eq!(photos.receive(id, 0, first.to_vec()).await.unwrap(), 100);
        // The answer got lost, so the part comes again.
        assert_eq!(photos.receive(id, 0, first.to_vec()).await.unwrap(), 100);
        // A part in between is missing.
        assert_eq!(photos.receive(id, 200, second.to_vec()).await.unwrap(), 100);
        assert_eq!(photos.received(id).await.unwrap(), 100);
        photos.receive(id, 100, second.to_vec()).await.unwrap();

        for _ in 0..2 {
            photos.complete(id, checksum(&photo)).await.unwrap();
        }
        assert_eq!(photos.received(id).await.unwrap(), photo.len() as u64);
        assert!(!photos.read(id, PhotoSize::Small).await.unwrap().is_empty());
        photos.delete(id).await.unwrap();
        photos.delete(id).await.unwrap();
        assert!(matches!(photos.read(id, PhotoSize::Small).await, Err(Error::NotFound(_))));
    }

    #[tokio::test]
    async fn a_damaged_upload_starts_over() {
        let (_directory, photos) = photos();
        let id = PhotoId::generate();
        photos.receive(id, 0, b"damaged".to_vec()).await.unwrap();
        let completed = photos.complete(id, checksum(b"photo")).await;
        assert!(matches!(completed, Err(Error::Invalid(_))));
        assert_eq!(photos.received(id).await.unwrap(), 0);
    }
}
