//! What is in the file. `docs/export-format.md` describes it for other programs, so a change here
//! needs one there, and a new version unless older versions of Tesseract can ignore it.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use tesseract_core::{
    FoundCode, FullRecord, Location, PastPlace, PastStock, PhotoId, PlaceId, Places, RecordId,
    VersionId, WorkspaceId,
};
use time::OffsetDateTime;
use uuid::Uuid;

pub const FORMAT: &str = "tesseract-export";
pub const VERSION: u32 = 1;

pub const README_NAME: &str = "README.txt";
pub const MANIFEST_NAME: &str = "tesseract.json";
pub const RECORDS_NAME: &str = "records.jsonl";
pub const PHOTOS_NAME: &str = "photos";

pub const README: &str = "\
This is an export from Tesseract. You can import it in the settings of any Tesseract.

tesseract.json  The workspaces and their places
records.jsonl   The notes and items, one in each line, as JSON
photos          The photos of the items and notes

The format is described at
https://github.com/AlexDicy/Tesseract/blob/main/docs/export-format.md

This file is not encrypted. Whoever has it can read everything in it, and the photos may say where
they were taken.
";

/// Read before the rest, which another version may have changed.
#[derive(Deserialize)]
pub struct Header {
    pub format: String,
    pub version: u32,
}

#[derive(Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub version: u32,
    #[serde(with = "time::serde::rfc3339")]
    pub exported_at: OffsetDateTime,
    pub workspaces: Vec<Workspace>,
}

#[derive(Serialize, Deserialize)]
pub struct Workspace {
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub places: Vec<Place>,
}

#[derive(Serialize, Deserialize)]
pub struct Place {
    pub id: Uuid,
    pub parent_id: Option<Uuid>,
    pub name: String,
    pub location: Option<Coordinates>,
}

#[derive(Serialize, Deserialize)]
pub struct Coordinates {
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Record {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub text: String,
    pub context: Option<String>,
    #[serde(default)]
    pub stock: Vec<Stock>,
    #[serde(default)]
    pub photos: Vec<Photo>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    /// Newest first.
    #[serde(default)]
    pub versions: Vec<Version>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Stock {
    pub count: u32,
    pub place: Option<NamedPlace>,
}

/// The names are for people and other programs. For a record, the place in the manifest counts.
#[derive(Clone, Serialize, Deserialize)]
pub struct NamedPlace {
    pub id: Uuid,
    #[serde(default)]
    pub path: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Photo {
    pub id: Uuid,
    pub file: String,
    /// Nothing if the photo was not read yet.
    pub codes: Option<Vec<Code>>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Code {
    pub format: String,
    pub text: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Version {
    pub text: String,
    pub context: Option<String>,
    #[serde(default)]
    pub stock: Vec<Stock>,
    #[serde(with = "time::serde::rfc3339")]
    pub saved_at: OffsetDateTime,
}

impl From<&tesseract_core::Place> for Place {
    fn from(place: &tesseract_core::Place) -> Self {
        let location = place.location.map(|location| Coordinates {
            latitude: location.latitude(),
            longitude: location.longitude(),
        });
        Self {
            id: place.id.0,
            parent_id: place.parent.map(|parent| parent.0),
            name: place.name.clone(),
            location,
        }
    }
}

impl TryFrom<&Place> for tesseract_core::Place {
    type Error = tesseract_core::Error;

    fn try_from(place: &Place) -> tesseract_core::Result<Self> {
        let location = place.location.as_ref();
        let location = location.map(|at| Location::new(at.latitude, at.longitude)).transpose()?;
        Ok(Self {
            id: PlaceId(place.id),
            parent: place.parent_id.map(PlaceId),
            name: place.name.clone(),
            location,
        })
    }
}

impl From<PastStock> for Stock {
    fn from(PastStock { count, place }: PastStock) -> Self {
        let place = place.map(|PastPlace { id, path }| NamedPlace { id: id.0, path });
        Self { count, place }
    }
}

impl From<Stock> for PastStock {
    fn from(Stock { count, place }: Stock) -> Self {
        let place = place.map(|NamedPlace { id, path }| PastPlace { id: PlaceId(id), path });
        Self { count, place }
    }
}

impl Record {
    /// Leaves out the photos that have no file.
    pub fn new(full: FullRecord, places: &Places, files: &HashMap<PhotoId, String>) -> Self {
        let FullRecord { record, versions, mut codes } = full;
        let stock = record.stock.into_iter().map(|stock| {
            let place = stock.place.map(|id| NamedPlace {
                id: id.0,
                path: places.path(id).into_iter().map(str::to_owned).collect(),
            });
            Stock { count: stock.count, place }
        });
        let photos = record.photos.iter().filter_map(|id| {
            let file = files.get(id)?.clone();
            let codes = codes.remove(id).map(|codes| {
                let codes = codes.into_iter();
                codes.map(|FoundCode { format, text }| Code { format, text }).collect()
            });
            Some(Photo { id: id.0, file, codes })
        });
        let versions = versions.into_iter().map(|version| Version {
            text: version.text,
            context: version.context,
            stock: version.stock.into_iter().map(Into::into).collect(),
            saved_at: version.saved_at,
        });
        Self {
            id: record.id.0,
            workspace_id: record.workspace.0,
            text: record.text,
            context: record.context,
            stock: stock.collect(),
            photos: photos.collect(),
            created_at: record.created_at,
            updated_at: record.updated_at,
            versions: versions.collect(),
        }
    }

    /// Also returns the file of each photo.
    pub fn into_full(self) -> (FullRecord, HashMap<PhotoId, String>) {
        let stock = self.stock.into_iter().map(|Stock { count, place }| tesseract_core::Stock {
            count,
            place: place.map(|place| PlaceId(place.id)),
        });
        let mut photos = Vec::new();
        let mut codes = HashMap::new();
        let mut files = HashMap::new();
        for photo in self.photos {
            let id = PhotoId(photo.id);
            photos.push(id);
            files.insert(id, photo.file);
            if let Some(read) = photo.codes {
                let read = read.into_iter().map(|Code { format, text }| FoundCode { format, text });
                codes.insert(id, read.collect());
            }
        }
        let versions = self.versions.into_iter().map(|version| tesseract_core::Version {
            id: VersionId::generate(),
            text: version.text,
            context: version.context,
            stock: version.stock.into_iter().map(Into::into).collect(),
            saved_at: version.saved_at,
        });
        let record = tesseract_core::Record {
            id: RecordId(self.id),
            workspace: WorkspaceId(self.workspace_id),
            text: self.text,
            context: self.context,
            stock: stock.collect(),
            photos,
            created_at: self.created_at,
            updated_at: self.updated_at,
        };
        (FullRecord { record, versions: versions.collect(), codes }, files)
    }
}
