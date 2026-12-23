//! What everything that keeps files in the data folder needs.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, ErrorKind, Seek, SeekFrom, Write};
use std::path::Path;

/// Other accounts on the machine cannot look inside.
pub fn create_private_dir(path: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

/// In bytes. Nothing if there is no such file.
pub fn size_of(path: &Path) -> io::Result<Option<u64>> {
    unless_missing(fs::metadata(path)).map(|file| file.map(|file| file.len()))
}

/// Adds a part to an upload that has arrived up to the offset, and returns its new size.
pub fn write_part(path: &Path, offset: u64, part: &[u8]) -> io::Result<u64> {
    // A repeated part may arrive together with the first attempt. Both write the same bytes to the
    // same position, which would go wrong when appending.
    let mut file = OpenOptions::new().create(true).write(true).truncate(false).open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    file.write_all(part)?;
    Ok(offset + part.len() as u64)
}

pub fn remove_file_if_exists(path: &Path) -> io::Result<()> {
    unless_missing(fs::remove_file(path)).map(drop)
}

pub fn remove_dir_if_exists(path: &Path) -> io::Result<()> {
    unless_missing(fs::remove_dir_all(path)).map(drop)
}

fn unless_missing<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        result => result.map(Some),
    }
}
