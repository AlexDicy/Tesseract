use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tesseract_core::{Error, Result};
use time::OffsetDateTime;
use time::format_description::StaticFormatDescription;
use time::macros::format_description;
use tokio::time::sleep;

use crate::SqliteStorage;

/// Sorts by time.
const NAME: StaticFormatDescription =
    format_description!("tesseract-[year][month][day]T[hour][minute][second]Z.db");
const MAX_AGE: time::Duration = time::Duration::days(1);
const CHECK_INTERVAL: Duration = Duration::from_secs(10 * 60);

/// Daily copies of the SQLite database, of which only the newest are kept.
pub struct Backups {
    pub storage: SqliteStorage,
    pub directory: PathBuf,
    pub keep: usize,
}

impl Backups {
    /// Makes a copy whenever the newest is a day old. Never ends.
    pub async fn run(self) {
        loop {
            match self.create_if_due(OffsetDateTime::now_utc()).await {
                Ok(Some(path)) => tracing::info!("saved a backup to {}", path.display()),
                Ok(None) => {}
                Err(error) => tracing::error!(error = ?error, "could not make a backup"),
            }
            sleep(CHECK_INTERVAL).await;
        }
    }

    async fn create_if_due(&self, now: OffsetDateTime) -> Result<Option<PathBuf>> {
        let newest = self.existing().map_err(Error::storage)?.pop();
        if newest.is_some_and(|path| path > self.directory.join(name(now - MAX_AGE))) {
            return Ok(None);
        }
        self.create(now).await.map(Some)
    }

    pub async fn create(&self, now: OffsetDateTime) -> Result<PathBuf> {
        let path = copy(&self.storage, &self.directory, &name(now)).await?;
        let mut old = self.existing().map_err(Error::storage)?;
        old.truncate(old.len().saturating_sub(self.keep));
        for path in old {
            fs::remove_file(path).map_err(Error::storage)?;
        }
        Ok(path)
    }

    /// Oldest first.
    fn existing(&self) -> io::Result<Vec<PathBuf>> {
        let mut paths = Vec::new();
        for entry in fs::read_dir(&self.directory)? {
            let entry = entry?;
            let name = entry.file_name();
            if name.to_str().is_some_and(is_backup) {
                paths.push(entry.path());
            }
        }
        paths.sort();
        Ok(paths)
    }
}

/// Repeating a failed update replaces its own copy only, so the copies from before stay.
pub(crate) async fn before_update(
    storage: &SqliteStorage,
    directory: &Path,
    version: i64,
) -> Result<()> {
    let name = format!("tesseract-before-update-{version}.db");
    let path = copy(storage, directory, &name).await?;
    tracing::info!("updating the database, saved a copy to {}", path.display());
    Ok(())
}

async fn copy(storage: &SqliteStorage, directory: &Path, name: &str) -> Result<PathBuf> {
    let path = directory.join(name);
    // Never leaves an incomplete copy under the final name.
    let partial = directory.join("tesseract.part");
    create_private_file(&partial).map_err(Error::storage)?;
    storage.copy_to(&partial).await?;
    File::open(&partial).and_then(|file| file.sync_all()).map_err(Error::storage)?;
    fs::rename(&partial, &path).map_err(Error::storage)?;
    Ok(path)
}

fn name(time: OffsetDateTime) -> String {
    time.format(NAME).expect("a time has all parts of the name")
}

fn is_backup(name: &str) -> bool {
    time::PrimitiveDateTime::parse(name, NAME).is_ok()
}

/// Empty, and only readable by its owner, because it will hold everyone's notes.
fn create_private_file(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

#[cfg(test)]
mod tests {
    use sqlx::SqlitePool;
    use sqlx::sqlite::SqliteConnectOptions;
    use tesseract_core::{PersonStorage, User, UserId, Workspace, WorkspaceId};
    use time::macros::datetime;

    use super::*;
    use crate::sqlite::MIGRATIONS;

    #[tokio::test]
    async fn keeps_the_newest_daily_copies() {
        let directory = tempfile::tempdir().unwrap();
        let storage =
            SqliteStorage::open(&directory.path().join("test.db"), directory.path()).await.unwrap();
        let backups = Backups { storage, directory: directory.path().to_owned(), keep: 2 };
        // From an earlier attempt that was interrupted.
        fs::write(directory.path().join("tesseract.part"), "incomplete").unwrap();

        let start = datetime!(2026-02-27 12:00 UTC);
        let oldest = backups.create_if_due(start).await.unwrap().unwrap();
        assert_eq!(backups.create_if_due(start + time::Duration::hours(23)).await.unwrap(), None);

        let ada = User { id: UserId::generate(), name: "Ada".to_owned() };
        let workspace = Workspace { id: WorkspaceId::generate(), name: "Personal".to_owned() };
        backups.storage.create_user(&ada, &workspace).await.unwrap();
        let mut newest = Vec::new();
        for day in 1..=2 {
            let now = start + time::Duration::days(day);
            newest.push(backups.create_if_due(now).await.unwrap().unwrap());
        }
        assert!(!oldest.exists());
        assert_eq!(backups.existing().unwrap(), newest);

        let restored = SqliteStorage::open(&newest[0], directory.path()).await.unwrap();
        assert_eq!(restored.user_by_name("Ada").await.unwrap(), Some(ada));
    }

    #[tokio::test]
    async fn copies_the_database_before_an_update() {
        let directory = tempfile::tempdir().unwrap();
        let connect = async |name| {
            let path = directory.path().join(name);
            let options = SqliteConnectOptions::new().filename(path).create_if_missing(true);
            SqlitePool::connect_with(options).await.unwrap()
        };
        let old = connect("test.db").await;
        MIGRATIONS.run_to(1, &old).await.unwrap();
        old.close().await;

        let database = directory.path().join("test.db");
        SqliteStorage::open(&database, directory.path()).await.unwrap();

        let copy = connect("tesseract-before-update-2.db").await;
        let migrations: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations")
            .fetch_one(&copy)
            .await
            .unwrap();
        assert_eq!(migrations, 1);
    }

    #[tokio::test]
    async fn makes_no_copy_without_an_update() {
        let directory = tempfile::tempdir().unwrap();
        let backups = tempfile::tempdir().unwrap();
        for _ in 0..2 {
            let database = directory.path().join("test.db");
            SqliteStorage::open(&database, backups.path()).await.unwrap();
        }
        assert_eq!(fs::read_dir(backups.path()).unwrap().count(), 0);
    }
}
