use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tesseract_core::{
    Error, FullRecord, PhotoId, Places, Result, Role, User, UserId, WorkspaceAccess, WorkspaceId,
};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::archive::{Archive, Entry};
use crate::format::{
    FORMAT, MANIFEST_NAME, Manifest, PHOTOS_NAME, README, README_NAME, RECORDS_NAME, Record,
    VERSION, Workspace,
};
use crate::shelf::{Transfer, read_json, write_json};
use crate::{MAX_AGE, Transfers, blocking, persistently};

const ENTRIES: &str = "entries.json";
const PAGE: u32 = 100;

/// A file that is being prepared or can be downloaded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Export {
    pub id: Uuid,
    user: Uuid,
    pub workspaces: Vec<ExportedWorkspace>,
    pub created_at: OffsetDateTime,
    pub status: ExportStatus,
    pub records: u64,
    pub photos: u64,
    /// Photos that Tesseract should have, but that are not in its folder.
    pub missing_photos: u64,
    /// In bytes, once it is ready.
    pub size: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExportedWorkspace {
    id: Uuid,
    /// The export of an owner says more.
    by_owner: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportStatus {
    Preparing,
    Ready,
    Failed,
}

impl ExportedWorkspace {
    pub fn id(&self) -> Uuid {
        self.id
    }
}

impl Export {
    /// When it is deleted.
    pub fn expires_at(&self) -> OffsetDateTime {
        self.created_at + MAX_AGE
    }
}

impl Transfer for Export {
    const NAME: &str = "export";

    fn id(&self) -> Uuid {
        self.id
    }

    fn user(&self) -> UserId {
        UserId(self.user)
    }

    fn used_at(&self) -> OffsetDateTime {
        self.created_at
    }
}

impl Transfers {
    pub fn export(&self, user: &User) -> Option<Export> {
        self.exports.of(user.id)
    }

    /// Starts to prepare a file with these workspaces, and deletes the user's earlier one. Can be
    /// repeated with the same id.
    pub async fn start_export(
        &self,
        user: &User,
        id: Uuid,
        workspaces: &[WorkspaceId],
    ) -> Result<Export> {
        if workspaces.is_empty() {
            return Err(Error::Invalid("choose at least one workspace"));
        }
        let mut chosen: Vec<ExportedWorkspace> = Vec::with_capacity(workspaces.len());
        for workspace in workspaces {
            let access = self.tesseract.open_workspace(user, *workspace).await?;
            if chosen.iter().all(|other| other.id != workspace.0) {
                let by_owner = access.role() == Role::Owner;
                chosen.push(ExportedWorkspace { id: workspace.0, by_owner });
            }
        }
        let export = Export {
            id,
            user: user.id.0,
            workspaces: chosen,
            created_at: OffsetDateTime::now_utc(),
            status: ExportStatus::Preparing,
            records: 0,
            photos: 0,
            missing_photos: 0,
            size: 0,
        };
        let (export, is_new) = self.exports.add(export)?;
        if is_new {
            self.continue_export(export.clone());
        }
        Ok(export)
    }

    pub fn delete_export(&self, user: &User, id: Uuid) -> Result<()> {
        self.exports.remove(user.id, id)
    }

    /// Fails if the user has lost access to a workspace in it.
    pub async fn open_export(&self, user: &User, id: Uuid) -> Result<(Export, Archive)> {
        let export = self.exports.get(user.id, id)?;
        if export.status != ExportStatus::Ready {
            return Err(Error::NotFound(Export::NAME));
        }
        self.open_exported(user, &export).await?;
        let folder = self.exports.folder(id);
        let created_at = export.created_at;
        let archive = blocking(move || {
            let entries: Vec<Entry> = read_json(&folder.join(ENTRIES))?;
            Ok(Archive::new(&folder, &entries, created_at))
        });
        Ok((export, archive.await?))
    }

    async fn open_exported(&self, user: &User, export: &Export) -> Result<Vec<WorkspaceAccess>> {
        let mut accesses = Vec::with_capacity(export.workspaces.len());
        for ExportedWorkspace { id, by_owner } in &export.workspaces {
            let access = self.tesseract.open_workspace(user, WorkspaceId(*id)).await?;
            if *by_owner && access.role() < Role::Owner {
                return Err(Error::NotAllowed);
            }
            accesses.push(access);
        }
        Ok(accesses)
    }

    /// Does nothing if there is nothing left to do.
    pub(crate) fn continue_export(&self, export: Export) {
        if export.status != ExportStatus::Preparing {
            return;
        }
        let transfers = self.clone();
        tokio::spawn(async move {
            let id = export.id;
            let Err(error) = persistently(|| transfers.prepare(&export)).await else { return };
            // Otherwise the person has deleted it.
            if transfers.exports.change(id, |export| export.status = ExportStatus::Failed).is_ok() {
                tracing::error!(error = ?error, "could not prepare an export");
            }
        });
    }

    /// Starts from the beginning, because records may have changed since an interrupted attempt.
    async fn prepare(&self, export: &Export) -> Result<()> {
        let id = export.id;
        let folder = self.exports.folder(id);
        self.exports.change(id, |export| {
            (export.records, export.photos, export.missing_photos) = (0, 0, 0);
        })?;
        let new_folder = folder.clone();
        blocking(move || {
            match fs::remove_dir_all(new_folder.join(PHOTOS_NAME)) {
                Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
                _ => fs::create_dir(new_folder.join(PHOTOS_NAME))?,
            }
            fs::write(new_folder.join(RECORDS_NAME), "")?;
            fs::write(new_folder.join(README_NAME), README)
        })
        .await?;

        let user = self.tesseract.user(UserId(export.user)).await?;
        let accesses = self.open_exported(&user, export).await?;
        let mut workspaces = Vec::with_capacity(accesses.len());
        let mut photos = Vec::new();
        for access in &accesses {
            let places = self.tesseract.places_to_export(access).await?;
            workspaces.push(Workspace {
                id: access.workspace().id.0,
                name: access.workspace().name.clone(),
                places: places.iter().map(Into::into).collect(),
            });
            self.export_records(id, access, &Places::new(places), &mut photos).await?;
        }
        let manifest = Manifest {
            format: FORMAT.to_owned(),
            version: VERSION,
            exported_at: export.created_at,
            workspaces,
        };
        let created_at = export.created_at;
        let size = blocking(move || {
            write_json(&folder.join(MANIFEST_NAME), &manifest)?;
            let mut entries = Vec::with_capacity(3 + photos.len());
            for name in [README_NAME, MANIFEST_NAME, RECORDS_NAME] {
                entries.push(Entry::read(&folder, name.to_owned())?);
            }
            entries.append(&mut photos);
            write_json(&folder.join(ENTRIES), &entries)?;
            Ok(Archive::new(&folder, &entries, created_at).size())
        })
        .await?;
        self.exports.change(id, |export| {
            export.size = size;
            export.status = ExportStatus::Ready;
        })
    }

    async fn export_records(
        &self,
        id: Uuid,
        access: &WorkspaceAccess,
        places: &Places,
        photos: &mut Vec<Entry>,
    ) -> Result<()> {
        let mut after = None;
        loop {
            let page = self.tesseract.full_records(access, after, PAGE).await?;
            let Some(last) = page.last() else { return Ok(()) };
            after = Some(last.record.position());
            let count = page.len() as u64;
            let (mut found, mut missing) = (0, 0);
            let mut lines = Vec::new();
            for full in page {
                let files = self.export_photos(id, access, &full, photos).await?;
                found += files.len() as u64;
                missing += (full.record.photos.len() - files.len()) as u64;
                let record = Record::new(full, places, &files);
                serde_json::to_writer(&mut lines, &record).map_err(Error::storage)?;
                lines.push(b'\n');
            }
            let path = self.exports.folder(id).join(RECORDS_NAME);
            blocking(move || {
                std::io::Write::write_all(&mut OpenOptions::new().append(true).open(path)?, &lines)
            })
            .await?;
            self.exports.change(id, |export| {
                export.records += count;
                export.photos += found;
                export.missing_photos += missing;
            })?;
        }
    }

    /// Returns the file of each photo that is there.
    async fn export_photos(
        &self,
        id: Uuid,
        access: &WorkspaceAccess,
        full: &FullRecord,
        entries: &mut Vec<Entry>,
    ) -> Result<HashMap<PhotoId, String>> {
        let folder = self.exports.folder(id);
        let mut files = HashMap::new();
        for photo in &full.record.photos {
            let path = folder.join(PHOTOS_NAME).join(photo.to_string());
            match self.tesseract.export_photo(access, *photo, &path).await {
                Err(Error::NotFound(_)) => continue,
                copied => copied?,
            }
            let folder = folder.clone();
            let entry = blocking(move || {
                let name = add_extension(path)?;
                Entry::read(&folder, format!("{PHOTOS_NAME}/{name}"))
            });
            let entry = entry.await?;
            files.insert(*photo, entry.name.clone());
            entries.push(entry);
        }
        Ok(files)
    }
}

/// Returns the new name.
fn add_extension(path: PathBuf) -> std::io::Result<String> {
    let mut start = [0; 4];
    File::open(&path)?.read_exact(&mut start)?;
    let named = path.with_extension(match &start {
        b"RIFF" => "webp",
        b"\x89PNG" => "png",
        _ => "jpg",
    });
    fs::rename(&path, &named)?;
    Ok(named.file_name().unwrap_or_default().to_string_lossy().into_owned())
}
