//! What leaves an install in an export, and enters another one in an import.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use sha2::{Digest, Sha256};
use time::{OffsetDateTime, UtcOffset};
use uuid::Uuid;

use crate::code::worth_keeping;
use crate::service::{add_stock, now, valid_draft, valid_name};
use crate::{
    Checksum, Draft, FoundCode, PastPlace, PastStock, PhotoId, PhotoSize, Place, PlaceId, Record,
    RecordId, RecordPosition, Result, Role, Stock, Tesseract, User, Version, VersionId,
    WorkspaceAccess,
};

/// A record with everything that belongs to it, except for the photos themselves.
#[derive(Clone, Debug, PartialEq)]
pub struct FullRecord {
    pub record: Record,
    /// Newest first.
    pub versions: Vec<Version>,
    /// What was read from its photos. Leaves out photos that were not read yet.
    pub codes: HashMap<PhotoId, Vec<FoundCode>>,
}

impl FullRecord {
    /// Applies the same rules as saving does, because a file may contain anything.
    pub fn checked(self) -> Result<Self> {
        let Self { record, mut versions, codes } = self;
        let Record { text, context, stock, photos, .. } = record;
        let Draft { text, context, stock, photos } =
            valid_draft(Draft { text, context, stock, photos })?;
        for version in &mut versions {
            let Version { text, context, stock, saved_at, .. } = version;
            let places = stock.iter().map(|PastStock { count, place }| Stock {
                count: *count,
                place: place.as_ref().map(|place| place.id),
            });
            let draft = Draft {
                text: std::mem::take(text),
                context: context.take(),
                stock: places.collect(),
                photos: Vec::new(),
            };
            Draft { text: *text, context: *context, .. } = valid_draft(draft)?;
            for name in stock.iter().flat_map(|stock| &stock.place).flat_map(|place| &place.path) {
                valid_name(name)?;
            }
            *saved_at = storable(*saved_at);
        }
        let record = Record {
            text,
            context,
            stock,
            photos,
            created_at: storable(record.created_at),
            updated_at: storable(record.updated_at),
            ..record
        };
        Ok(Self { record, versions, codes })
    }
}

impl Tesseract {
    /// Newest first, starting after the given position.
    pub async fn full_records(
        &self,
        access: &WorkspaceAccess,
        after: Option<RecordPosition>,
        limit: u32,
    ) -> Result<Vec<FullRecord>> {
        let records = self.recent(access, None, after, limit).await?;
        let photos = Vec::from_iter(records.iter().flat_map(|record| record.photos.clone()));
        let mut read = self.storage.codes_by_photo(&photos).await?;
        let mut full = Vec::with_capacity(records.len());
        for record in records {
            let versions = self.storage.versions(record.id).await?;
            let codes = record.photos.iter().filter_map(|photo| read.remove_entry(photo)).collect();
            full.push(FullRecord { record, versions, codes });
        }
        Ok(full)
    }

    /// Outermost first. Only an owner gets the locations, which nobody can see in Tesseract.
    pub async fn places_to_export(&self, access: &WorkspaceAccess) -> Result<Vec<Place>> {
        let mut places = self.storage.places(access.id()).await?;
        if access.role() < Role::Owner {
            places.iter_mut().for_each(|place| place.location = None);
        }
        Ok(outermost_first(places).unwrap_or_default())
    }

    /// An owner gets exactly what was uploaded. That can say where the photo was taken, so others
    /// get the copy that they can see.
    pub async fn export_photo(
        &self,
        access: &WorkspaceAccess,
        id: PhotoId,
        to: &Path,
    ) -> Result<()> {
        let size = (access.role() < Role::Owner).then_some(PhotoSize::Large);
        self.photos.copy_to(id, size, to).await
    }

    /// Adds the places that the workspace does not have, and returns which one each has become.
    /// A place with the same name in the same position is the same. Outer places must come first.
    ///
    /// Can be repeated.
    pub async fn import_places(
        &self,
        access: &WorkspaceAccess,
        new: &[Place],
    ) -> Result<HashMap<PlaceId, PlaceId>> {
        access.require(Role::Editor)?;
        let mut ids = HashSet::new();
        let mut names = HashMap::new();
        for place in self.storage.places(access.id()).await? {
            ids.insert(place.id);
            names.insert((place.parent, place.name.to_lowercase()), place.id);
        }
        let mut imported = HashMap::new();
        for place in new {
            let parent = place.parent.and_then(|parent| imported.get(&parent).copied());
            let name = valid_name(&place.name)?;
            let location = place.location.filter(|_| parent.is_none());
            let mut wanted = Place { id: place.id, parent, name, location };
            let name = (parent, wanted.name.to_lowercase());
            let id = loop {
                if ids.contains(&wanted.id) {
                    break wanted.id;
                }
                if let Some(same) = names.get(&name) {
                    break *same;
                }
                if self.storage.insert_place(access.id(), &wanted).await? {
                    ids.insert(wanted.id);
                    names.insert(name, wanted.id);
                    break wanted.id;
                }
                // Another workspace has a place with this id.
                wanted.id = PlaceId(derived(access.id().0, wanted.id.0));
            };
            imported.insert(place.id, id);
        }
        Ok(imported)
    }

    /// The id to import a record with, or nothing if the user already has it in one of their
    /// workspaces or in the trash. It only differs from the given one if that belongs to somebody
    /// else, and is always the same for the same user.
    pub async fn id_to_import(&self, user: &User, mut id: RecordId) -> Result<Option<RecordId>> {
        let accesses = self.open_workspaces(user).await?;
        let editable = accesses.iter().filter(|access| access.role() >= Role::Editor);
        let editable: HashSet<_> = editable.map(WorkspaceAccess::id).collect();
        while let Some(workspace) = self.storage.workspace_of(id).await? {
            if editable.contains(&workspace) {
                return Ok(None);
            }
            id = RecordId(derived(user.id.0, id.0));
        }
        Ok(Some(id))
    }

    /// Returns the photo's new id, for the record to be imported with this id. Can be repeated.
    pub async fn import_photo(
        &self,
        access: &WorkspaceAccess,
        record: RecordId,
        id: PhotoId,
        photo: Vec<u8>,
        codes: Option<Vec<FoundCode>>,
    ) -> Result<PhotoId> {
        let id = PhotoId(derived(record.0, id.0));
        self.start_photo(access, id).await?;
        if self.photo(access, id).await?.is_complete {
            return Ok(id);
        }
        // What an interrupted attempt has left.
        self.photos.delete(id).await?;
        let checksum = Checksum(Sha256::digest(&photo).into());
        self.receive_photo(access, id, 0, photo).await?;
        self.photos.complete(id, checksum).await?;
        if let Some(codes) = codes {
            // Before the photo is complete, so that it is not read again. Otherwise the codes that
            // the person removed would come back.
            self.storage.set_codes(id, &worth_keeping(codes)).await?;
        }
        self.storage.set_photo_complete(id).await?;
        self.photo_arrived.notify_one();
        Ok(id)
    }

    /// Saves a record with its versions and dates. Its photos must have their new ids, and its
    /// places are replaced by the imported ones. Returns false if the id is taken.
    pub async fn import_record(
        &self,
        access: &WorkspaceAccess,
        full: FullRecord,
        places: &HashMap<PlaceId, PlaceId>,
    ) -> Result<bool> {
        access.require(Role::Editor)?;
        let FullRecord { mut record, mut versions, .. } = full.checked()?;
        record.workspace = access.id();
        let mut stock = Vec::new();
        for Stock { count, place } in record.stock {
            let place = place.and_then(|place| places.get(&place).copied());
            add_stock(&mut stock, Stock { count, place });
        }
        record.stock = stock;
        // The ids of versions are in the order of the changes.
        for version in versions.iter_mut().rev() {
            version.id = VersionId::generate();
            for PastStock { place, .. } in &mut version.stock {
                if let Some(PastPlace { id, .. }) = place {
                    *id = places.get(id).copied().unwrap_or(*id);
                }
            }
        }
        self.insert(access, &record, &versions).await
    }
}

/// Nothing if a place is there twice, or not inside an outermost one.
pub fn outermost_first(places: Vec<Place>) -> Option<Vec<Place>> {
    let count = places.len();
    let mut inside: HashMap<Option<PlaceId>, Vec<Place>> = HashMap::new();
    let mut ids = HashSet::new();
    for place in places {
        if !ids.insert(place.id) {
            return None;
        }
        inside.entry(place.parent).or_default().push(place);
    }
    let mut sorted = inside.remove(&None).unwrap_or_default();
    let mut next = 0;
    while let Some(place) = sorted.get(next) {
        sorted.extend(inside.remove(&Some(place.id)).unwrap_or_default());
        next += 1;
    }
    (sorted.len() == count).then_some(sorted)
}

/// Always the same for the same ids.
fn derived(space: Uuid, id: Uuid) -> Uuid {
    Uuid::new_v5(&space, id.as_bytes())
}

/// SQLite sorts times as texts, so they must all be in the same time zone.
fn storable(time: OffsetDateTime) -> OffsetDateTime {
    time.to_offset(UtcOffset::UTC).truncate_to_microsecond().min(now())
}
