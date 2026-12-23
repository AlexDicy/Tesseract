use std::collections::HashMap;
use std::fs::{self, DirBuilder, File};
use std::io::{self, BufReader, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use serde::de::DeserializeOwned;
use tesseract_core::{Error, Result, UserId};
use time::OffsetDateTime;
use uuid::Uuid;

const STATE: &str = "state.json";

pub trait Transfer: Clone + Serialize + DeserializeOwned {
    const NAME: &str;

    fn id(&self) -> Uuid;
    fn user(&self) -> UserId;
    /// When the person or Tesseract last did something with it.
    fn used_at(&self) -> OffsetDateTime;
}

/// Exports or imports, each with a folder for its files. What it says about them is also in that
/// folder, for after a restart.
pub struct Shelf<T> {
    path: PathBuf,
    transfers: Mutex<HashMap<Uuid, T>>,
}

impl<T: Transfer> Shelf<T> {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        create_private_dir(&path)?;
        let mut transfers = HashMap::new();
        for entry in fs::read_dir(&path)? {
            let folder = entry?.path();
            match read_json::<T>(&folder.join(STATE)) {
                Ok(transfer) => _ = transfers.insert(transfer.id(), transfer),
                // Tesseract stopped while it was created or deleted.
                Err(_) => remove_dir(&folder)?,
            }
        }
        Ok(Self { path, transfers: Mutex::new(transfers) })
    }

    pub fn folder(&self, id: Uuid) -> PathBuf {
        self.path.join(id.to_string())
    }

    pub fn all(&self) -> Vec<T> {
        self.lock().values().cloned().collect()
    }

    pub fn of(&self, user: UserId) -> Option<T> {
        self.lock().values().find(|transfer| transfer.user() == user).cloned()
    }

    pub fn get(&self, user: UserId, id: Uuid) -> Result<T> {
        let found = self.lock().get(&id).filter(|transfer| transfer.user() == user).cloned();
        found.ok_or(Error::NotFound(T::NAME))
    }

    /// Replaces the user's earlier one. If the id is taken, returns the one that has it.
    pub fn add(&self, new: T) -> Result<(T, bool)> {
        let mut transfers = self.lock();
        if let Some(existing) = transfers.get(&new.id()) {
            let is_same = existing.user() == new.user();
            return if is_same {
                Ok((existing.clone(), false))
            } else {
                Err(Error::AlreadyExists(T::NAME))
            };
        }
        let earlier = transfers.values().find(|transfer| transfer.user() == new.user());
        if let Some(id) = earlier.map(T::id) {
            transfers.remove(&id);
            remove_dir(&self.folder(id)).map_err(Error::storage)?;
        }
        self.save(&new).map_err(Error::storage)?;
        transfers.insert(new.id(), new.clone());
        Ok((new, true))
    }

    /// Fails if it was deleted in the meantime, which is how background work finds out.
    pub fn change<R>(&self, id: Uuid, change: impl FnOnce(&mut T) -> R) -> Result<R> {
        let mut transfers = self.lock();
        let transfer = transfers.get_mut(&id).ok_or(Error::NotFound(T::NAME))?;
        let mut changed = transfer.clone();
        let result = change(&mut changed);
        self.save(&changed).map_err(Error::storage)?;
        *transfer = changed;
        Ok(result)
    }

    pub fn remove(&self, user: UserId, id: Uuid) -> Result<()> {
        self.get(user, id)?;
        self.lock().remove(&id);
        remove_dir(&self.folder(id)).map_err(Error::storage)
    }

    pub fn remove_older(&self, than: OffsetDateTime) -> io::Result<usize> {
        let mut transfers = self.lock();
        let old = transfers.values().filter(|transfer| transfer.used_at() < than);
        let old = Vec::from_iter(old.map(T::id));
        for id in &old {
            transfers.remove(id);
            remove_dir(&self.folder(*id))?;
        }
        Ok(old.len())
    }

    fn save(&self, transfer: &T) -> io::Result<()> {
        let folder = self.folder(transfer.id());
        create_private_dir(&folder)?;
        let new = folder.join("state.json.new");
        write_json(&new, transfer)?;
        fs::rename(new, folder.join(STATE))
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<Uuid, T>> {
        self.transfers.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> io::Result<T> {
    Ok(serde_json::from_reader(BufReader::new(File::open(path)?))?)
}

pub fn write_json(path: &Path, value: &impl Serialize) -> io::Result<()> {
    fs::write(path, serde_json::to_vec(value)?)
}

/// Other accounts on the machine cannot look inside.
fn create_private_dir(path: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

fn remove_dir(path: &Path) -> io::Result<()> {
    // First, so that what is left after an interruption is recognized.
    _ = fs::remove_file(path.join(STATE));
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
