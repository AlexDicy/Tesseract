use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("could not download {url}")]
    Request {
        url: String,
        #[source]
        source: Box<ureq::Error>,
    },
    #[error("could not write {path}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{url} is not the expected file")]
    WrongContent { url: String },
}

pub struct ModelFile {
    pub name: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
}

impl ModelFile {
    /// Downloads the file if it is missing. It only gets its name once its checksum is right.
    pub fn ensure(&self, directory: &Path) -> Result<PathBuf, DownloadError> {
        let path = directory.join(self.name);
        if path.exists() {
            return Ok(path);
        }
        let write_error = |source| DownloadError::Write { path: path.clone(), source };
        fs::create_dir_all(directory).map_err(write_error)?;

        let response = ureq::get(self.url).call().map_err(|source| DownloadError::Request {
            url: self.url.to_owned(),
            source: Box::new(source),
        })?;
        let partial = directory.join(format!("{}.{}.part", self.name, std::process::id()));
        let checksum =
            copy_with_checksum(response.into_body().into_reader(), &partial).map_err(write_error);
        let result = match checksum {
            Ok(checksum) if checksum == self.sha256 => {
                fs::rename(&partial, &path).map_err(write_error)
            }
            Ok(_) => Err(DownloadError::WrongContent { url: self.url.to_owned() }),
            Err(error) => Err(error),
        };
        if result.is_err() {
            let _ = fs::remove_file(&partial);
        }
        result.map(|()| path)
    }
}

fn copy_with_checksum(mut from: impl Read, to: &Path) -> io::Result<String> {
    let mut file = File::create(to)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = from.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        file.write_all(&buffer[..read])?;
    }
    file.sync_all()?;
    Ok(hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}
