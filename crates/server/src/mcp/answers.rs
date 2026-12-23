//! What the tools answer.

use rmcp::schemars::{self, JsonSchema};
use serde::Serialize;
use tesseract_core::{Code, PastStock, PlaceId, Places, Record, Stock, Version};
use time::OffsetDateTime;
use uuid::Uuid;

use super::inputs::Count;

#[derive(Serialize, JsonSchema)]
pub struct Found {
    pub about: &'static str,
    pub notes: Vec<Note>,
}

/// A note, or an item if it has stock
#[derive(Serialize, JsonSchema)]
pub struct Note {
    #[schemars(with = "String")]
    id: Uuid,
    workspace: String,
    text: String,
    context: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    stock: Vec<Count>,
    /// How many photos it has, which view_photo shows
    photos: usize,
    /// Read from its photos, such as barcodes and serial numbers
    #[serde(skip_serializing_if = "Vec::is_empty")]
    codes: Vec<ReadCode>,
    #[serde(with = "time::serde::rfc3339")]
    #[schemars(with = "String")]
    last_changed: OffsetDateTime,
}

#[derive(Serialize, JsonSchema)]
struct ReadCode {
    /// Such as "QR Code" or "EAN-13"
    format: String,
    text: String,
}

impl Note {
    pub fn new(record: Record, workspace: String, places: &Places, codes: Vec<Code>) -> Self {
        let stock = record.stock.into_iter().map(|Stock { count, place }| Count {
            count,
            place: place.map(|place| path(places, place)).unwrap_or_default(),
        });
        Self {
            id: record.id.0,
            workspace,
            text: record.text,
            context: record.context,
            stock: stock.collect(),
            photos: record.photos.len(),
            codes: codes
                .into_iter()
                .map(|Code { format, text, .. }| ReadCode { format, text })
                .collect(),
            last_changed: record.updated_at,
        }
    }
}

pub fn path(places: &Places, id: PlaceId) -> Vec<String> {
    places.path(id).into_iter().map(str::to_owned).collect()
}

#[derive(Serialize, JsonSchema)]
pub struct SavedNote {
    pub is_saved: bool,
    pub about: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<Note>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub similar_notes: Vec<Note>,
}

#[derive(Serialize, JsonSchema)]
pub struct Correction {
    pub about: &'static str,
    pub before: EarlierText,
    pub now: Note,
}

#[derive(Serialize, JsonSchema)]
pub struct EarlierText {
    pub text: String,
    pub context: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct Deleted {
    pub about: &'static str,
    pub notes: Vec<DeletedNote>,
}

#[derive(Serialize, JsonSchema)]
pub struct DeletedNote {
    #[serde(flatten)]
    pub note: Note,
    #[serde(with = "time::serde::rfc3339")]
    #[schemars(with = "String")]
    pub deleted_at: OffsetDateTime,
    /// Until then it can be restored
    #[serde(with = "time::serde::rfc3339")]
    #[schemars(with = "String")]
    pub deleted_for_good_at: OffsetDateTime,
}

#[derive(Serialize, JsonSchema)]
pub struct Versions {
    pub about: &'static str,
    pub now: Note,
    /// Newest first
    pub versions: Vec<EarlierVersion>,
    /// How many older ones there are, which only the web page shows
    pub older_versions: usize,
}

#[derive(Serialize, JsonSchema)]
pub struct EarlierVersion {
    #[schemars(with = "String")]
    version_id: Uuid,
    text: String,
    context: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    stock: Vec<Count>,
    /// When it was saved like this
    #[serde(with = "time::serde::rfc3339")]
    #[schemars(with = "String")]
    saved_at: OffsetDateTime,
}

impl From<Version> for EarlierVersion {
    fn from(Version { id, text, context, stock, saved_at }: Version) -> Self {
        let stock = stock.into_iter().map(|PastStock { count, place }| Count {
            count,
            place: place.map(|place| place.path).unwrap_or_default(),
        });
        Self { version_id: id.0, text, context, stock: stock.collect(), saved_at }
    }
}

#[derive(Serialize, JsonSchema)]
pub struct KnownPlaces {
    /// The first one is where things are saved if no other is named
    pub workspaces: Vec<PlacesInWorkspace>,
}

#[derive(Serialize, JsonSchema)]
pub struct PlacesInWorkspace {
    pub workspace: String,
    /// Each from the outermost place to the innermost
    pub places: Vec<Vec<String>>,
}
