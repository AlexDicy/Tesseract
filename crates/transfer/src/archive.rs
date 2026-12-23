//! A ZIP file that is put together while it is read, so that it needs no second copy of the photos
//! and can be read from any position. Nothing in it is compressed, because photos already are.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// UTF-8 names.
const FLAGS: u16 = 1 << 11;
/// Larger values are in an additional field, for which the short one is set to this.
const LONG: u32 = u32::MAX;
const LONG_ID: u16 = 1;
const MANY: u16 = u16::MAX;
const VERSION: u16 = 20;
const VERSION_WITH_LONG: u16 = 45;
const UNIX: u16 = 3 << 8;
/// A file that only its owner can read.
const ATTRIBUTES: u32 = 0o100_600 << 16;

/// A file in the folder that becomes part of the archive under the same name.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub size: u64,
    pub crc: u32,
}

impl Entry {
    pub fn read(folder: &Path, name: String) -> io::Result<Self> {
        let mut file = File::open(folder.join(&name))?;
        let mut hasher = crc32fast::Hasher::new();
        let mut buffer = vec![0; 128 * 1024];
        let mut size = 0;
        loop {
            let count = file.read(&mut buffer)?;
            if count == 0 {
                return Ok(Self { name, size, crc: hasher.finalize() });
            }
            hasher.update(&buffer[..count]);
            size += count as u64;
        }
    }
}

enum Content {
    Bytes(Vec<u8>),
    File(PathBuf),
}

struct Segment {
    start: u64,
    size: u64,
    content: Content,
}

pub struct Archive {
    segments: Vec<Segment>,
    size: u64,
    position: u64,
    /// The file of the segment with this index.
    open: Option<(usize, File)>,
}

impl Archive {
    pub fn new(folder: &Path, entries: &[Entry], time: OffsetDateTime) -> Self {
        let mut archive = Self { segments: Vec::new(), size: 0, position: 0, open: None };
        let time = dos_time(time);
        let mut directory = Vec::new();
        for entry in entries {
            directory.extend(directory_entry(entry, time, archive.size));
            archive.add_bytes(local_header(entry, time));
            archive.add(entry.size, Content::File(folder.join(&entry.name)));
        }
        let end = end(entries.len() as u64, directory.len() as u64, archive.size);
        archive.add_bytes(directory);
        archive.add_bytes(end);
        archive
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    fn add_bytes(&mut self, bytes: Vec<u8>) {
        self.add(bytes.len() as u64, Content::Bytes(bytes));
    }

    fn add(&mut self, size: u64, content: Content) {
        // An empty one would look like the end.
        if size > 0 {
            self.segments.push(Segment { start: self.size, size, content });
            self.size += size;
        }
    }
}

impl Read for Archive {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.position >= self.size {
            return Ok(0);
        }
        let index = self.segments.partition_point(|segment| segment.start <= self.position) - 1;
        let Segment { start, size, content } = &self.segments[index];
        let offset = self.position - start;
        let count = buffer.len().min(usize::try_from(size - offset).unwrap_or(usize::MAX));
        let buffer = &mut buffer[..count];
        match content {
            Content::Bytes(bytes) => {
                let offset = offset as usize;
                buffer.copy_from_slice(&bytes[offset..offset + count]);
            }
            Content::File(path) => {
                if self.open.as_ref().is_none_or(|(open, _)| *open != index) {
                    self.open = Some((index, File::open(path)?));
                }
                let (_, file) = self.open.as_mut().expect("it has just been opened");
                file.seek(SeekFrom::Start(offset))?;
                file.read_exact(buffer)?;
            }
        }
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for Archive {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let position = match to {
            SeekFrom::Start(position) => Some(position),
            SeekFrom::End(offset) => self.size.checked_add_signed(offset),
            SeekFrom::Current(offset) => self.position.checked_add_signed(offset),
        };
        self.position = position.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.position)
    }
}

macro_rules! bytes {
    ($($value:expr),* $(,)?) => {{
        let mut bytes = Vec::new();
        $(bytes.extend_from_slice(&$value.to_le_bytes());)*
        bytes
    }};
}

/// Replaces values that are too large for a short field, and returns them as an additional one.
fn long_field(values: &mut [&mut u64]) -> Vec<u8> {
    let mut long = Vec::new();
    for value in values {
        if **value >= u64::from(LONG) {
            long.extend(value.to_le_bytes());
            **value = u64::from(LONG);
        }
    }
    if long.is_empty() {
        return long;
    }
    let mut field = bytes!(LONG_ID, long.len() as u16);
    field.append(&mut long);
    field
}

fn version(long: &[u8]) -> u16 {
    if long.is_empty() { VERSION } else { VERSION_WITH_LONG }
}

fn local_header(Entry { name, size, crc }: &Entry, (date, time): (u16, u16)) -> Vec<u8> {
    let (mut packed, mut unpacked) = (*size, *size);
    let long = long_field(&mut [&mut unpacked, &mut packed]);
    let mut header = bytes!(
        0x0403_4b50_u32,
        version(&long),
        FLAGS,
        0_u16, // not compressed
        time,
        date,
        crc,
        packed as u32,
        unpacked as u32,
        name.len() as u16,
        long.len() as u16,
    );
    header.extend(name.as_bytes());
    header.extend(long);
    header
}

fn directory_entry(entry: &Entry, (date, time): (u16, u16), mut offset: u64) -> Vec<u8> {
    let Entry { name, size, crc } = entry;
    let (mut packed, mut unpacked) = (*size, *size);
    let long = long_field(&mut [&mut unpacked, &mut packed, &mut offset]);
    let mut header = bytes!(
        0x0201_4b50_u32,
        UNIX | version(&long),
        version(&long),
        FLAGS,
        0_u16, // not compressed
        time,
        date,
        crc,
        packed as u32,
        unpacked as u32,
        name.len() as u16,
        long.len() as u16,
        0_u16, // comment
        0_u16, // disk
        0_u16, // kind of content
        ATTRIBUTES,
        offset as u32,
    );
    header.extend(name.as_bytes());
    header.extend(long);
    header
}

fn end(count: u64, size: u64, offset: u64) -> Vec<u8> {
    let mut end = Vec::new();
    let is_long = count >= u64::from(MANY) || size.max(offset) >= u64::from(LONG);
    if is_long {
        end.extend(bytes!(
            0x0606_4b50_u32,
            44_u64, // the size of what follows
            UNIX | VERSION_WITH_LONG,
            VERSION_WITH_LONG,
            0_u32, // disk
            0_u32, // disk of the directory
            count,
            count,
            size,
            offset,
        ));
        end.extend(bytes!(0x0706_4b50_u32, 0_u32, offset + size, 1_u32));
    }
    let short_count = count.min(u64::from(MANY)) as u16;
    end.extend(bytes!(
        0x0605_4b50_u32,
        0_u16, // disk
        0_u16, // disk of the directory
        short_count,
        short_count,
        size.min(u64::from(LONG)) as u32,
        offset.min(u64::from(LONG)) as u32,
        0_u16, // comment
    ));
    end
}

fn dos_time(time: OffsetDateTime) -> (u16, u16) {
    let year = u16::try_from(time.year() - 1980).unwrap_or_default().min(127);
    let date = year << 9 | u16::from(u8::from(time.month())) << 5 | u16::from(time.day());
    let time = u16::from(time.hour()) << 11
        | u16::from(time.minute()) << 5
        | u16::from(time.second().min(59) / 2);
    (date, time)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use time::macros::datetime;
    use zip::ZipArchive;

    use super::*;

    const TIME: OffsetDateTime = datetime!(2026-12-23 17:30:10 UTC);

    #[test]
    fn can_be_read_from_every_position() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("caffè.txt"), "espresso").unwrap();
        fs::write(folder.path().join("empty"), "").unwrap();
        let entries = ["caffè.txt", "empty"];
        let entries = entries.map(|name| Entry::read(folder.path(), name.to_owned()).unwrap());
        let mut archive = Archive::new(folder.path(), &entries, TIME);
        let mut whole = Vec::new();
        archive.read_to_end(&mut whole).unwrap();
        assert_eq!(whole.len() as u64, archive.size());
        for start in 0..=whole.len() {
            archive.seek(SeekFrom::Start(start as u64)).unwrap();
            let mut rest = Vec::new();
            archive.read_to_end(&mut rest).unwrap();
            assert_eq!(rest, whole[start..]);
        }

        let mut zip = ZipArchive::new(archive).unwrap();
        assert_eq!(io::read_to_string(zip.by_name("caffè.txt").unwrap()).unwrap(), "espresso");
        assert_eq!(io::read_to_string(zip.by_name("empty").unwrap()).unwrap(), "");
    }

    /// The large file has a hole, so it takes no space on the disk.
    #[test]
    fn can_be_larger_than_4_gb_and_have_many_files() {
        const SIZE: u64 = 5 << 30;
        let folder = tempfile::tempdir().unwrap();
        File::create(folder.path().join("large")).unwrap().set_len(SIZE).unwrap();
        fs::write(folder.path().join("last"), "espresso").unwrap();
        let mut entries = vec![Entry { name: "large".to_owned(), size: SIZE, crc: 0 }];
        entries.resize(70_000, Entry::read(folder.path(), "last".to_owned()).unwrap());
        let mut zip = ZipArchive::new(Archive::new(folder.path(), &entries, TIME)).unwrap();
        assert_eq!(zip.by_name("large").unwrap().size(), SIZE);
        let last = zip.by_name("last").unwrap();
        assert!(last.header_start() > SIZE);
        assert_eq!(io::read_to_string(last).unwrap(), "espresso");
    }
}
