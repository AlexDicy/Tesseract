//! Reads an uploaded file completely before anything is imported from it. It may contain anything.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tesseract_core::{Error, FullRecord, MAX_PHOTO_BYTES, Place, outermost_first, valid_name};
use uuid::Uuid;
use zip::ZipArchive;
use zip::result::ZipError;

use crate::format::{
    FORMAT, Header, MANIFEST_NAME, Manifest, RECORDS_NAME, Record, VERSION, Workspace,
};
use crate::shelf::write_json;

const MAX_MANIFEST_BYTES: u64 = 64 << 20;
/// For one record with all of its versions.
const MAX_LINE_BYTES: u64 = 64 << 20;
/// Texts compress well, but a small file must not fill the disk.
const MAX_GROWTH: u64 = 20;
const FREE_GROWTH: u64 = 64 << 20;
/// More would not help anyone to find out what is wrong.
const MAX_PROBLEMS: usize = 20;

pub type UploadedFile = ZipArchive<BufReader<File>>;

/// What is in an uploaded file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Contents {
    pub workspaces: Vec<WorkspaceContents>,
    /// How many records cannot be imported.
    pub refused_records: u64,
    /// The first of them, with the reasons.
    pub problems: Vec<Problem>,
    /// Photos that records mention, but that are not in the file.
    pub missing_photos: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceContents {
    pub id: Uuid,
    pub name: String,
    pub records: u64,
    pub photos: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Problem {
    /// In `records.jsonl`, counted from 1.
    pub line: u64,
    pub reason: String,
}

/// Why a file cannot be imported at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refusal {
    /// It is something else, or damaged.
    Unreadable,
    NewerVersion,
}

pub enum Failure {
    Refused(Refusal),
    /// Not the fault of the uploaded file.
    Failed(io::Error),
}

impl From<ZipError> for Failure {
    fn from(error: ZipError) -> Self {
        match error {
            ZipError::Io(error) => reading_failure(error),
            _ => Self::Refused(Refusal::Unreadable),
        }
    }
}

/// The errors for damaged files have no number from the operating system.
fn reading_failure(error: io::Error) -> Failure {
    match error.raw_os_error() {
        Some(_) => Failure::Failed(error),
        None => Failure::Refused(Refusal::Unreadable),
    }
}

type Result<T> = std::result::Result<T, Failure>;

const UNREADABLE: Failure = Failure::Refused(Refusal::Unreadable);

pub fn open(path: &Path) -> io::Result<std::result::Result<UploadedFile, ZipError>> {
    Ok(ZipArchive::new(BufReader::new(File::open(path)?)))
}

/// Writes the places of each workspace and the records that can be imported to the folder.
pub fn check(upload: &Path, folder: &Path) -> Result<Contents> {
    let size = upload.metadata().map_err(Failure::Failed)?.len();
    let mut budget = Budget(size.saturating_mul(MAX_GROWTH).saturating_add(FREE_GROWTH));
    let mut file = open(upload).map_err(Failure::Failed)??;

    let manifest = budget.read(&mut file, MANIFEST_NAME, MAX_MANIFEST_BYTES)?;
    let header: Header = parse(&manifest)?;
    if header.format != FORMAT {
        return Err(UNREADABLE);
    }
    if header.version > VERSION {
        return Err(Failure::Refused(Refusal::NewerVersion));
    }
    let manifest: Manifest = parse(&manifest)?;
    let mut checker = Checker::new(manifest.workspaces, &file)?;
    checker.save_places(folder).map_err(Failure::Failed)?;
    checker.check_records(&mut file, &mut budget, &folder.join(RECORDS_NAME))?;
    for photo in &checker.used_photos {
        budget.skip(&mut file, photo, MAX_PHOTO_BYTES)?;
    }
    Ok(checker.contents)
}

/// Reads one photo of a file that was checked.
pub fn read_photo(file: &mut UploadedFile, name: &str) -> io::Result<Vec<u8>> {
    let mut photo = Vec::new();
    file.by_name(name)?.take(MAX_PHOTO_BYTES).read_to_end(&mut photo)?;
    Ok(photo)
}

fn parse<T: DeserializeOwned>(json: &[u8]) -> Result<T> {
    serde_json::from_slice(json).map_err(|_| UNREADABLE)
}

/// How many bytes may still be unpacked. The sizes that the file itself claims may be wrong.
struct Budget(u64);

impl Budget {
    fn read(&mut self, file: &mut UploadedFile, name: &str, limit: u64) -> Result<Vec<u8>> {
        let mut content = Vec::new();
        self.unpack(file.by_name(name)?, limit, &mut content)?;
        Ok(content)
    }

    /// Only checks that the content is undamaged.
    fn skip(&mut self, file: &mut UploadedFile, name: &str, limit: u64) -> Result<()> {
        self.unpack(file.by_name(name)?, limit, &mut io::sink())
    }

    fn unpack(&mut self, from: impl Read, limit: u64, to: &mut impl Write) -> Result<()> {
        let limit = limit.min(self.0);
        let size = io::copy(&mut from.take(limit + 1), to).map_err(reading_failure)?;
        self.spend(size.max(1), limit)
    }

    fn spend(&mut self, size: u64, limit: u64) -> Result<()> {
        if size > limit {
            return Err(UNREADABLE);
        }
        self.0 -= size;
        Ok(())
    }
}

struct Checker {
    contents: Contents,
    places: HashMap<Uuid, Vec<Place>>,
    photos: HashSet<String>,
    seen_records: HashSet<Uuid>,
    used_photos: HashSet<String>,
}

impl Checker {
    fn new(workspaces: Vec<Workspace>, file: &UploadedFile) -> Result<Self> {
        let mut contents = Vec::with_capacity(workspaces.len());
        let mut places = HashMap::new();
        for Workspace { id, name, places: inside } in workspaces {
            let sorted = inside.iter().map(checked_place).collect::<Option<_>>();
            let sorted = sorted.and_then(outermost_first).ok_or(UNREADABLE)?;
            let name = valid_name(&name).map_err(|_| UNREADABLE)?;
            if places.insert(id, sorted).is_some() {
                return Err(UNREADABLE);
            }
            contents.push(WorkspaceContents { id, name, records: 0, photos: 0 });
        }
        Ok(Self {
            contents: Contents {
                workspaces: contents,
                refused_records: 0,
                problems: Vec::new(),
                missing_photos: 0,
            },
            places,
            photos: file.file_names().flatten().map(Cow::into_owned).collect(),
            seen_records: HashSet::new(),
            used_photos: HashSet::new(),
        })
    }

    fn save_places(&self, folder: &Path) -> io::Result<()> {
        for (id, places) in &self.places {
            let places: Vec<crate::format::Place> = places.iter().map(Into::into).collect();
            write_json(&folder.join(places_name(*id)), &places)?;
        }
        Ok(())
    }

    fn check_records(
        &mut self,
        file: &mut UploadedFile,
        budget: &mut Budget,
        accepted: &Path,
    ) -> Result<()> {
        let mut accepted = BufWriter::new(File::create(accepted).map_err(Failure::Failed)?);
        let mut lines = BufReader::new(file.by_name(RECORDS_NAME)?);
        let mut line = Vec::new();
        for number in 1.. {
            line.clear();
            let limit = MAX_LINE_BYTES.min(budget.0);
            let mut limited = (&mut lines).take(limit + 1);
            let size = limited.read_until(b'\n', &mut line).map_err(reading_failure)?;
            if size == 0 {
                break;
            }
            budget.spend(size as u64, limit)?;
            if line.trim_ascii().is_empty() {
                continue;
            }
            match self.check_record(&line) {
                Ok(record) => {
                    accepted.write_all(&record).map_err(Failure::Failed)?;
                    accepted.write_all(b"\n").map_err(Failure::Failed)?;
                }
                Err(reason) => {
                    self.contents.refused_records += 1;
                    if self.contents.problems.len() < MAX_PROBLEMS {
                        self.contents.problems.push(Problem { line: number, reason });
                    }
                }
            }
        }
        accepted.flush().map_err(Failure::Failed)
    }

    /// Returns the record without the photos that are missing, or what is wrong with it.
    fn check_record(&mut self, line: &[u8]) -> std::result::Result<Vec<u8>, String> {
        let mut record: Record =
            serde_json::from_slice(line).map_err(|error| format!("this is no record: {error}"))?;
        let workspaces = &mut self.contents.workspaces;
        let workspace = workspaces.iter_mut().find(|other| other.id == record.workspace_id);
        let workspace = workspace.ok_or("its workspace is not in the file")?;
        let places = &self.places[&workspace.id];
        let mut used = record.stock.iter().filter_map(|stock| stock.place.as_ref());
        if used.any(|used| places.iter().all(|place| place.id.0 != used.id)) {
            return Err("one of its places is not in the file".to_owned());
        }
        if record.photos.iter().any(|photo| self.used_photos.contains(&photo.file)) {
            return Err("another record has the same photo".to_owned());
        }
        let photo_count = record.photos.len();
        record.photos.retain(|photo| self.photos.contains(&photo.file));
        let missing = photo_count - record.photos.len();

        let checked = serde_json::to_vec(&record).map_err(|error| error.to_string())?;
        let id = record.id;
        let files = Vec::from_iter(record.photos.iter().map(|photo| photo.file.clone()));
        let (full, by_photo) = record.into_full();
        full.checked().map(drop::<FullRecord>).map_err(|error: Error| error.to_string())?;
        if by_photo.values().collect::<HashSet<_>>().len() != files.len() {
            return Err("the same photo is there twice".to_owned());
        }
        if !self.seen_records.insert(id) {
            return Err("the same record is there twice".to_owned());
        }
        workspace.records += 1;
        workspace.photos += files.len() as u64;
        self.contents.missing_photos += missing as u64;
        self.used_photos.extend(files);
        Ok(checked)
    }
}

fn checked_place(place: &crate::format::Place) -> Option<Place> {
    let place = Place::try_from(place).ok()?;
    let is_valid = place.location.is_none() || place.parent.is_none();
    (is_valid && valid_name(&place.name).is_ok()).then_some(place)
}

pub fn places_name(workspace: Uuid) -> String {
    format!("places-{workspace}.json")
}
