use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, ErrorKind, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use tesseract_core::{
    Error, Place, PlaceId, Result, Role, Tesseract, User, UserId, WorkspaceId, retry,
};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::check::{self, Contents, Failure, Refusal, UploadedFile, places_name};
use crate::format::{self, RECORDS_NAME, Record};
use crate::shelf::{Transfer, read_json};
use crate::{Transfers, blocking, persistently};

const UPLOAD: &str = "upload.zip";

/// A file that is being uploaded, checked or imported, or was imported.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Import {
    pub id: Uuid,
    user: Uuid,
    pub file_name: String,
    /// In bytes.
    pub size: u64,
    used_at: OffsetDateTime,
    pub status: ImportStatus,
    /// Known once the file has been checked.
    pub contents: Option<Contents>,
    /// Which workspace each of the file goes into. The others are left out.
    into: BTreeMap<Uuid, Uuid>,
    pub progress: Progress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImportStatus {
    Uploading,
    Checking,
    Refused(Refusal),
    /// Waits until the user has chosen the workspaces.
    Ready,
    Importing,
    /// Something went wrong. What was imported until then stays, and the user can continue.
    Stopped,
    Done,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    /// Where the next record starts, in bytes.
    position: u64,
    pub added: u64,
    /// Records that the user already had, also in the trash.
    pub known: u64,
    /// Photos that could not be read.
    pub refused_photos: u64,
}

impl Import {
    /// How many records will be imported in total.
    pub fn total(&self) -> u64 {
        let workspaces = self.contents.iter().flat_map(|contents| &contents.workspaces);
        let chosen = workspaces.filter(|workspace| self.into.contains_key(&workspace.id));
        chosen.map(|workspace| workspace.records).sum()
    }

    fn is_working(&self) -> bool {
        matches!(self.status, ImportStatus::Checking | ImportStatus::Importing)
    }
}

impl Transfer for Import {
    const NAME: &str = "import";

    fn id(&self) -> Uuid {
        self.id
    }

    fn user(&self) -> UserId {
        UserId(self.user)
    }

    fn used_at(&self) -> OffsetDateTime {
        self.used_at
    }
}

impl Transfers {
    /// Also returns how many bytes of the file have arrived.
    pub async fn import(&self, user: &User) -> Result<Option<(Import, u64)>> {
        let Some(import) = self.imports.of(user.id) else { return Ok(None) };
        let received = self.received(&import).await?;
        Ok(Some((import, received)))
    }

    /// Starts an upload, or continues one with the same id. Replaces the user's earlier import,
    /// unless that is still going on.
    pub async fn start_import(
        &self,
        user: &User,
        id: Uuid,
        file_name: &str,
        size: u64,
    ) -> Result<(Import, u64)> {
        if size == 0 {
            return Err(Error::Invalid("the file is empty"));
        }
        let earlier = self.imports.of(user.id);
        if earlier.is_some_and(|earlier| earlier.id != id && earlier.is_working()) {
            return Err(Error::AlreadyExists("another import"));
        }
        let import = Import {
            id,
            user: user.id.0,
            file_name: file_name.chars().take(200).collect(),
            size,
            used_at: OffsetDateTime::now_utc(),
            status: ImportStatus::Uploading,
            contents: None,
            into: BTreeMap::new(),
            progress: Progress::default(),
        };
        let (import, _) = self.imports.add(import)?;
        let received = self.received(&import).await?;
        Ok((import, received))
    }

    /// Adds a part and returns how many bytes have arrived. Ignores a part that starts elsewhere
    /// than where the earlier ones end. Checks the file after the last one.
    pub async fn receive_import(
        &self,
        user: &User,
        id: Uuid,
        offset: u64,
        part: Vec<u8>,
    ) -> Result<u64> {
        let import = self.imports.get(user.id, id)?;
        if import.status != ImportStatus::Uploading {
            return self.received(&import).await;
        }
        if offset.saturating_add(part.len() as u64) > import.size {
            return Err(Error::Invalid("the file is larger than announced"));
        }
        let path = self.upload(id);
        let received = blocking(move || receive(&path, offset, &part)).await?;
        let is_complete = received == import.size;
        let is_first = self.imports.change(id, |import| {
            import.used_at = OffsetDateTime::now_utc();
            let was_uploading = import.status == ImportStatus::Uploading;
            if is_complete {
                import.status = ImportStatus::Checking;
            }
            was_uploading
        })?;
        if is_complete && is_first {
            self.continue_import(self.imports.get(user.id, id)?);
        }
        Ok(received)
    }

    /// Imports workspaces of the file into existing ones, or into new ones if there is no other.
    /// Leaves out those that are not named. Does nothing if the import has already started.
    pub async fn import_into(
        &self,
        user: &User,
        id: Uuid,
        workspaces: &[(WorkspaceId, Option<WorkspaceId>)],
    ) -> Result<Import> {
        let import = self.imports.get(user.id, id)?;
        let contents = match import {
            Import { status: ImportStatus::Ready, contents: Some(contents), .. } => contents,
            import => return Ok(import),
        };
        let mut into = BTreeMap::new();
        for (from, to) in workspaces {
            let found = contents.workspaces.iter().find(|workspace| workspace.id == from.0);
            let name = &found.ok_or(Error::NotFound("workspace in the file"))?.name;
            let to = match to {
                Some(to) => {
                    let access = self.tesseract.open_workspace(user, *to).await?;
                    if access.role() < Role::Editor {
                        return Err(Error::NotAllowed);
                    }
                    *to
                }
                None => new_workspace(&self.tesseract, user, *from, name).await?,
            };
            into.insert(from.0, to.0);
        }
        if into.is_empty() {
            return Err(Error::Invalid("choose at least one workspace"));
        }
        self.imports.change(id, |import| {
            import.into = into;
            import.status = ImportStatus::Importing;
        })?;
        let import = self.imports.get(user.id, id)?;
        self.continue_import(import.clone());
        Ok(import)
    }

    /// Continues where an import has stopped.
    pub fn retry_import(&self, user: &User, id: Uuid) -> Result<Import> {
        self.imports.get(user.id, id)?;
        let is_first = self.imports.change(id, |import| {
            let was_stopped = import.status == ImportStatus::Stopped;
            if was_stopped {
                let is_checked = import.contents.is_some();
                import.status =
                    if is_checked { ImportStatus::Importing } else { ImportStatus::Checking };
            }
            was_stopped
        })?;
        let import = self.imports.get(user.id, id)?;
        if is_first {
            self.continue_import(import.clone());
        }
        Ok(import)
    }

    /// Also stops it. What was imported until then stays.
    pub fn delete_import(&self, user: &User, id: Uuid) -> Result<()> {
        self.imports.remove(user.id, id)
    }

    /// Does nothing if it waits for the user or is done.
    pub(crate) fn continue_import(&self, import: Import) {
        if !import.is_working() {
            return;
        }
        let transfers = self.clone();
        tokio::spawn(async move {
            let id = import.id;
            let work = async || match import.status {
                ImportStatus::Checking => transfers.check(id).await,
                _ => transfers.import_records(&import).await,
            };
            let Err(error) = persistently(work).await else { return };
            let stop = |import: &mut Import| import.status = ImportStatus::Stopped;
            // Otherwise the person has deleted it.
            if transfers.imports.change(id, stop).is_ok() {
                tracing::error!(error = ?error, "an import has stopped");
            }
        });
    }

    async fn check(&self, id: Uuid) -> Result<()> {
        let folder = self.imports.folder(id);
        let upload = self.upload(id);
        let checked = blocking(move || match check::check(&upload, &folder) {
            Ok(contents) => Ok(Ok(contents)),
            Err(Failure::Refused(refusal)) => Ok(Err(refusal)),
            Err(Failure::Failed(error)) => Err(error),
        })
        .await?;
        let is_refused = checked.is_err();
        self.imports.change(id, |import| match checked {
            Ok(contents) => {
                import.contents = Some(contents);
                import.status = ImportStatus::Ready;
            }
            Err(refusal) => import.status = ImportStatus::Refused(refusal),
        })?;
        if is_refused { self.discard_files(id).await } else { Ok(()) }
    }

    async fn import_records(&self, import: &Import) -> Result<()> {
        let id = import.id;
        let folder = self.imports.folder(id);
        let user = self.tesseract.user(UserId(import.user)).await?;
        let mut places = HashMap::new();
        for (from, to) in &import.into {
            let access = self.tesseract.open_workspace(&user, WorkspaceId(*to)).await?;
            let path = folder.join(places_name(*from));
            let saved: Vec<format::Place> = blocking(move || read_json(&path)).await?;
            let saved = saved.iter().map(Place::try_from).collect::<Result<Vec<_>>>()?;
            places.insert(*from, self.tesseract.import_places(&access, &saved).await?);
        }
        let upload = self.upload(id);
        let source = Source {
            tesseract: &self.tesseract,
            user,
            file: blocking(move || Ok(Arc::new(Mutex::new(check::open(&upload)??)))).await?,
        };

        // Not from the given import, because this may be another attempt.
        let mut progress = self.imports.change(id, |import| import.progress)?;
        let mut records = Records::open(folder.join(RECORDS_NAME), progress.position).await?;
        while let Some(line) = records.next().await? {
            progress.position += line.len() as u64;
            let record: Record = serde_json::from_slice(&line).map_err(Error::storage)?;
            let Some(to) = import.into.get(&record.workspace_id) else { continue };
            let places = &places[&record.workspace_id];
            match retry(|| source.import(&record, WorkspaceId(*to), places)).await? {
                Some(refused_photos) => {
                    progress.added += 1;
                    progress.refused_photos += refused_photos;
                }
                None => progress.known += 1,
            }
            self.imports.change(id, |import| {
                import.progress = progress;
                import.used_at = OffsetDateTime::now_utc();
            })?;
        }
        self.imports.change(id, |import| import.status = ImportStatus::Done)?;
        self.discard_files(id).await
    }

    fn upload(&self, id: Uuid) -> PathBuf {
        self.imports.folder(id).join(UPLOAD)
    }

    async fn received(&self, import: &Import) -> Result<u64> {
        if import.status != ImportStatus::Uploading {
            return Ok(import.size);
        }
        let path = self.upload(import.id);
        blocking(move || received(&path)).await
    }

    /// Only what the user may still want to know stays.
    async fn discard_files(&self, id: Uuid) -> Result<()> {
        let paths = [self.upload(id), self.imports.folder(id).join(RECORDS_NAME)];
        blocking(move || {
            for path in paths {
                match fs::remove_file(path) {
                    Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
                    _ => {}
                }
            }
            Ok(())
        })
        .await
    }
}

/// With the same id as in the file if possible, so that the same workspace is recognized later.
async fn new_workspace(
    tesseract: &Tesseract,
    user: &User,
    from: WorkspaceId,
    name: &str,
) -> Result<WorkspaceId> {
    let existing = tesseract.workspaces(user).await?;
    if existing.iter().all(|membership| membership.workspace.id != from) {
        match tesseract.create_workspace(user, from, name).await {
            // It belongs to somebody else.
            Err(Error::AlreadyExists(_)) => {}
            created => return created.map(|membership| membership.workspace.id),
        }
    }
    let id = WorkspaceId::generate();
    tesseract.create_workspace(user, id, name).await?;
    Ok(id)
}

/// What the records of an import need.
struct Source<'a> {
    tesseract: &'a Tesseract,
    user: User,
    file: Arc<Mutex<UploadedFile>>,
}

impl Source<'_> {
    /// Returns how many of the record's photos could not be read, or nothing if the user already
    /// has the record. Can be repeated.
    async fn import(
        &self,
        record: &Record,
        to: WorkspaceId,
        places: &HashMap<PlaceId, PlaceId>,
    ) -> Result<Option<u64>> {
        // Checked each time, because someone may take the access away in the meantime.
        let access = self.tesseract.open_workspace(&self.user, to).await?;
        let (mut full, files) = record.clone().into_full();
        let Some(id) = self.tesseract.id_to_import(&self.user, full.record.id).await? else {
            return Ok(None);
        };
        full.record.id = id;
        let mut refused = 0;
        let mut photos = Vec::with_capacity(files.len());
        for photo in std::mem::take(&mut full.record.photos) {
            let codes = full.codes.remove(&photo);
            let content = self.read_photo(files[&photo].clone()).await?;
            match self.tesseract.import_photo(&access, id, photo, content, codes).await {
                Ok(photo) => photos.push(photo),
                Err(Error::UnsupportedPhoto) => refused += 1,
                Err(error) => return Err(error),
            }
        }
        full.record.photos = photos;
        let is_added = self.tesseract.import_record(&access, full, places).await?;
        Ok(is_added.then_some(refused))
    }

    async fn read_photo(&self, name: String) -> Result<Vec<u8>> {
        let file = Arc::clone(&self.file);
        blocking(move || {
            let mut file = file.lock().unwrap_or_else(PoisonError::into_inner);
            check::read_photo(&mut file, &name)
        })
        .await
    }
}

/// The lines that the check has accepted.
struct Records(Option<BufReader<File>>);

impl Records {
    async fn open(path: PathBuf, position: u64) -> Result<Self> {
        blocking(move || {
            let mut file = File::open(path)?;
            file.seek(SeekFrom::Start(position))?;
            Ok(Self(Some(BufReader::new(file))))
        })
        .await
    }

    async fn next(&mut self) -> Result<Option<Vec<u8>>> {
        let Some(mut file) = self.0.take() else { return Ok(None) };
        let (file, line) = blocking(move || {
            let mut line = Vec::new();
            file.read_until(b'\n', &mut line)?;
            Ok((file, line))
        })
        .await?;
        self.0 = Some(file);
        Ok((!line.is_empty()).then_some(line))
    }
}

fn receive(path: &Path, offset: u64, part: &[u8]) -> io::Result<u64> {
    let received = received(path)?;
    if offset != received {
        return Ok(received);
    }
    // A repeated part may arrive together with the first attempt. Both write the same bytes to the
    // same position, which would go wrong when appending.
    let mut file = OpenOptions::new().create(true).write(true).truncate(false).open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    file.write_all(part)?;
    Ok(offset + part.len() as u64)
}

fn received(path: &Path) -> io::Result<u64> {
    match fs::metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(0),
        file => Ok(file?.len()),
    }
}
