use std::fs::{self, DirBuilder};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use tesseract_core::{Storage, Tesseract, retry};
use tesseract_models::{LabelReader, PhotoModel, SearchModel};
use tesseract_photos::PhotoFolder;
use tesseract_storage::{Backups, PostgresStorage, SqliteStorage};

use crate::arguments::{BackupArguments, Settings};

pub struct Opened {
    pub tesseract: Tesseract,
    /// Unless PostgreSQL is used.
    sqlite: Option<SqliteStorage>,
    backup_dir: PathBuf,
}

impl Opened {
    pub async fn new(settings: &Settings) -> Result<Self> {
        Self::open(settings, async |url| PostgresStorage::connect(url).await).await
    }

    /// Waits for the database server, which may still be starting.
    pub async fn patiently(settings: &Settings) -> Result<Self> {
        Self::open(settings, async |url| retry(|| PostgresStorage::connect(url)).await).await
    }

    async fn open(
        settings: &Settings,
        connect: impl AsyncFnOnce(&str) -> tesseract_core::Result<PostgresStorage>,
    ) -> Result<Self> {
        create_private_dir(&settings.data_dir)?;
        let (storage, sqlite): (Arc<dyn Storage>, _) =
            match secret(&settings.database_url, &settings.database_url_file)? {
                Some(url) => (Arc::new(connect(&url).await?), None),
                None => {
                    let storage = open_sqlite(settings).await?;
                    (Arc::new(storage.clone()), Some(storage))
                }
            };
        let models = tesseract_models::Settings {
            directory: settings.data_dir.join("models"),
            onnx_runtime: settings.onnx_runtime.clone(),
            threads: settings.threads,
        };
        let chosen = settings.search_model.into();
        let others = SearchModel::ALL.into_iter().filter(|model| *model != chosen);
        let others = others.map(|model| model.embedder(models.clone())).collect();
        let chosen = chosen.embedder(models.clone());
        let photo_model =
            settings.photo_search.then(|| Arc::new(PhotoModel::new(models.clone())) as _);
        let label_reader = Arc::new(LabelReader::new(models));
        let photos = PhotoFolder::new(settings.data_dir.join("photos"), label_reader);
        let tesseract =
            Tesseract::open(storage, chosen, others, photo_model, Arc::new(photos)).await?;
        Ok(Self { tesseract, sqlite, backup_dir: settings.backup_dir() })
    }

    /// Nothing for PostgreSQL, which has its own tools for this.
    pub fn backups(&self, arguments: &BackupArguments) -> Option<Backups> {
        Some(Backups {
            storage: self.sqlite.clone()?,
            directory: self.backup_dir.clone(),
            keep: arguments.backups_kept.get(),
        })
    }
}

pub fn sqlite_path(settings: &Settings) -> PathBuf {
    settings.data_dir.join("tesseract.db")
}

pub async fn open_sqlite(settings: &Settings) -> Result<SqliteStorage> {
    let backup_dir = settings.backup_dir();
    create_private_dir(&backup_dir)?;
    Ok(SqliteStorage::open(&sqlite_path(settings), &backup_dir).await?)
}

/// A setting that is given directly or in a file.
pub fn secret(value: &Option<String>, file: &Option<PathBuf>) -> Result<Option<String>> {
    let Some(file) = file else { return Ok(value.clone()) };
    let content =
        fs::read_to_string(file).with_context(|| format!("could not read {}", file.display()))?;
    Ok(Some(content.trim().to_owned()))
}

/// Other accounts on the machine cannot look inside.
fn create_private_dir(path: &Path) -> Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path).with_context(|| format!("could not create {}", path.display()))
}
