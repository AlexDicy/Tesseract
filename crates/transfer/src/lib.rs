//! Exports workspaces as a file, and imports them again. The file is described in
//! `docs/export-format.md`.
//!
//! Both take a while, so they run in the background and continue after a restart. Everything about
//! one is in a folder of its own, so that nothing is left when the folder is gone.

mod archive;
mod check;
mod export;
mod format;
mod import;
mod shelf;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tesseract_core::{Error, Result, Tesseract};
use time::OffsetDateTime;
use tokio::task::spawn_blocking;
use tokio::time::sleep;

pub use crate::archive::Archive;
pub use crate::check::{Contents, Problem, Refusal, WorkspaceContents};
pub use crate::export::{Export, ExportStatus, ExportedWorkspace};
pub use crate::import::{Import, ImportStatus, Progress};

use crate::shelf::Shelf;

/// How long an export can be downloaded, and an import can be continued.
const MAX_AGE: time::Duration = time::Duration::days(7);
const PAUSE: Duration = Duration::from_secs(60);

/// Each user has at most one export and one import.
#[derive(Clone)]
pub struct Transfers {
    tesseract: Tesseract,
    exports: Arc<Shelf<Export>>,
    imports: Arc<Shelf<Import>>,
}

impl Transfers {
    pub fn open(tesseract: Tesseract, folder: &Path) -> Result<Self> {
        let exports = Shelf::open(folder.join("exports")).map_err(Error::storage)?;
        let imports = Shelf::open(folder.join("imports")).map_err(Error::storage)?;
        Ok(Self { tesseract, exports: Arc::new(exports), imports: Arc::new(imports) })
    }

    /// Continues what was interrupted when Tesseract stopped.
    pub fn resume(&self) {
        for export in self.exports.all() {
            self.continue_export(export);
        }
        for import in self.imports.all() {
            self.continue_import(import);
        }
    }

    /// Deletes what nobody has used for a week, and returns how much that was.
    pub async fn delete_old(&self) -> Result<usize> {
        let before = OffsetDateTime::now_utc() - MAX_AGE;
        let (exports, imports) = (Arc::clone(&self.exports), Arc::clone(&self.imports));
        blocking(move || Ok(exports.remove_older(before)? + imports.remove_older(before)?)).await
    }
}

/// For work with files, which would keep others waiting.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> Result<T> {
    spawn_blocking(work).await.map_err(Error::storage)?.map_err(Error::storage)
}

/// Repeats background work until the database is back.
async fn persistently<F>(mut work: impl FnMut() -> F) -> Result<()>
where
    F: Future<Output = Result<()>>,
{
    loop {
        match work().await {
            Err(error @ Error::Unavailable(_)) => {
                tracing::warn!(error = ?error, "waiting to continue a transfer");
                sleep(PAUSE).await;
            }
            result => return result,
        }
    }
}
