use std::collections::HashSet;
use std::hash::Hash;
use std::sync::Arc;

use time::OffsetDateTime;
use tokio::sync::Notify;

use crate::search_models::SearchModels;
use crate::secrets::find_secret;
use crate::{
    Draft, Embedder, Error, LastChange, PhotoEmbedder, PhotoFiles, PlaceId, Record, RecordId,
    RecordPosition, Result, Role, Stock, Storage, Version, WorkspaceAccess, WorkspaceId,
};

pub(crate) const FIRST_WORKSPACE: &str = "Personal";
const MAX_NAME_CHARS: usize = 64;
/// About as much as the embedding model can read.
const MAX_TEXT_CHARS: usize = 6_000;
const MAX_COUNT: u32 = 1_000_000;
const MAX_STOCK: usize = 50;
const MAX_PHOTOS: usize = 10;

/// Everything Tesseract can do, for the command line, the API and the MCP server.
#[derive(Clone)]
pub struct Tesseract {
    pub(crate) storage: Arc<dyn Storage>,
    pub(crate) models: Arc<SearchModels>,
    /// Unless photos are not searched.
    pub(crate) photo_model: Option<Arc<dyn PhotoEmbedder>>,
    pub(crate) photos: Arc<dyn PhotoFiles>,
    /// Wakes the reader of photos.
    pub(crate) photo_arrived: Arc<Notify>,
}

impl Tesseract {
    /// Search uses the chosen model, unless one of the others has more vectors. Then
    /// [`refresh_embeddings`](Self::refresh_embeddings) changes to the chosen one.
    pub async fn open(
        storage: Arc<dyn Storage>,
        chosen: Box<dyn Embedder>,
        others: Vec<Box<dyn Embedder>>,
        photo_model: Option<Arc<dyn PhotoEmbedder>>,
        photos: Arc<dyn PhotoFiles>,
    ) -> Result<Self> {
        let models = SearchModels::new(chosen, others, &storage.embedding_counts().await?);
        Ok(Self {
            storage,
            models: Arc::new(models),
            photo_model,
            photos,
            photo_arrived: Arc::default(),
        })
    }

    /// Fails if the database cannot be reached.
    pub async fn check(&self) -> Result<()> {
        self.storage.ping().await
    }

    /// The caller chooses the id, so that repeating a save after a lost answer returns the
    /// record that is already there instead of adding another.
    pub async fn save(
        &self,
        access: &WorkspaceAccess,
        id: RecordId,
        draft: Draft,
    ) -> Result<Record> {
        access.require(Role::Editor)?;
        let draft = valid_draft(draft)?;
        let now = now();
        let record = Record {
            id,
            workspace: access.id(),
            text: draft.text,
            context: draft.context,
            stock: draft.stock,
            photos: draft.photos,
            created_at: now,
            updated_at: now,
        };
        if self.insert(access, &record, &[]).await? {
            return Ok(record);
        }
        self.record(access, id).await.map_err(|error| match error {
            // The id belongs to another workspace, or to a record in the trash.
            Error::NotFound(_) => Error::AlreadyExists("record"),
            error => error,
        })
    }

    /// Returns false, and changes nothing, if the id is taken.
    pub(crate) async fn insert(
        &self,
        access: &WorkspaceAccess,
        record: &Record,
        versions: &[Version],
    ) -> Result<bool> {
        let found_by = self.found_by(&record.text, record.context.as_deref()).await?;
        self.storage.insert_record(access.id(), record, versions, found_by.index()).await
    }

    /// Keeps what the record said before as a [`Version`].
    pub async fn update(
        &self,
        access: &WorkspaceAccess,
        id: RecordId,
        draft: Draft,
    ) -> Result<Record> {
        access.require(Role::Editor)?;
        let draft = valid_draft(draft)?;
        let mut before = self.record(access, id).await?;
        let found_by = self.found_by(&draft.text, draft.context.as_deref()).await?;
        loop {
            let replaced = self.replaced_version(access, &before, &draft).await?;
            let last_change = before.updated_at;
            let record = Record {
                text: draft.text.clone(),
                context: draft.context.clone(),
                stock: draft.stock.clone(),
                photos: draft.photos.clone(),
                updated_at: now(),
                ..before
            };
            let updated = self
                .storage
                .update_record(
                    access.id(),
                    &record,
                    last_change,
                    replaced.as_ref(),
                    found_by.index(),
                )
                .await?;
            if updated {
                return Ok(record);
            }
            // Someone has just changed it.
            before = self.record(access, id).await?;
        }
    }

    pub async fn record(&self, access: &WorkspaceAccess, id: RecordId) -> Result<Record> {
        let mut found = self.storage.records(&[access.id()], &[id]).await?;
        found.pop().ok_or(Error::NotFound("record"))
    }

    /// For a copy on a device: what has to be there, and whether it is up to date.
    pub async fn last_changes(&self, accesses: &[WorkspaceAccess]) -> Result<Vec<LastChange>> {
        if accesses.is_empty() {
            return Ok(Vec::new());
        }
        self.storage.last_changes(&ids(accesses)).await
    }

    /// In any order, without those that are not in the workspaces.
    pub async fn records(
        &self,
        accesses: &[WorkspaceAccess],
        records: &[RecordId],
    ) -> Result<Vec<Record>> {
        if accesses.is_empty() {
            return Ok(Vec::new());
        }
        self.storage.records(&ids(accesses), records).await
    }

    /// Finds out which of the workspaces a record is in.
    pub async fn locate<'a>(
        &self,
        accesses: &'a [WorkspaceAccess],
        id: RecordId,
    ) -> Result<(&'a WorkspaceAccess, Record)> {
        let mut found = self.storage.records(&ids(accesses), &[id]).await?;
        let record = found.pop().ok_or(Error::NotFound("record"))?;
        let access = accesses.iter().find(|access| access.id() == record.workspace);
        Ok((access.ok_or(Error::NotFound("record"))?, record))
    }

    /// Moves a record with its photos. An item stays in the places with the same names, which are
    /// added to the other workspace if it does not have them.
    ///
    /// Can be repeated.
    pub async fn move_record(
        &self,
        from: &WorkspaceAccess,
        to: &WorkspaceAccess,
        id: RecordId,
    ) -> Result<Record> {
        from.require(Role::Editor)?;
        to.require(Role::Editor)?;
        loop {
            let mut record = match self.record(from, id).await {
                Err(Error::NotFound(_)) => return self.record(to, id).await,
                found => found?,
            };
            if from.id() == to.id() {
                return Ok(record);
            }
            let places = self.places(from).await?;
            for stock in &mut record.stock {
                if let Some(place) = stock.place {
                    stock.place = Some(self.place_named(to, &places.path(place)).await?);
                }
            }
            record.workspace = to.id();
            // Otherwise someone has just changed it.
            if self.storage.move_record(from.id(), &record).await? {
                return Ok(record);
            }
        }
    }

    /// Newest first, starting after the given position. With a place, only the items in it and in
    /// the places inside it.
    pub async fn recent(
        &self,
        access: &WorkspaceAccess,
        place: Option<PlaceId>,
        after: Option<RecordPosition>,
        limit: u32,
    ) -> Result<Vec<Record>> {
        let places = match place {
            Some(place) => {
                let places = self.places(access).await?;
                places.get(place).ok_or(Error::NotFound("place"))?;
                Some(places.within(place))
            }
            None => None,
        };
        self.storage.recent_records(access.id(), places.as_deref(), after, limit).await
    }
}

pub(crate) fn ids(accesses: &[WorkspaceAccess]) -> Vec<WorkspaceId> {
    accesses.iter().map(WorkspaceAccess::id).collect()
}

/// In microseconds, which every database can keep.
pub(crate) fn now() -> OffsetDateTime {
    OffsetDateTime::now_utc().truncate_to_microsecond()
}

pub fn valid_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        Err(Error::Invalid("the name is empty"))
    } else if name.chars().count() > MAX_NAME_CHARS {
        Err(Error::Invalid("the name is longer than 64 characters"))
    } else if name.chars().any(char::is_control) {
        Err(Error::Invalid("the name contains invisible characters"))
    } else {
        Ok(name.to_owned())
    }
}

pub(crate) fn valid_draft(mut draft: Draft) -> Result<Draft> {
    let text = valid_text(&draft.text, "the text is empty")?.to_owned();
    let context = draft
        .context
        .take()
        .map(|context| context.trim().to_owned())
        .filter(|context| !context.is_empty());

    let length = text.chars().count() + context.as_deref().map_or(0, |c| c.chars().count());
    if length > MAX_TEXT_CHARS {
        return Err(Error::Invalid("text and context are longer than 6,000 characters together"));
    }
    for part in [Some(&text), context.as_ref()].into_iter().flatten() {
        if part.contains('\0') {
            // PostgreSQL cannot store it.
            return Err(Error::Invalid("the text contains an invalid character"));
        }
        if let Some(kind) = find_secret(part) {
            return Err(Error::ContainsSecret(kind));
        }
    }
    check_stock(&draft.stock)?;
    if draft.photos.len() > MAX_PHOTOS || has_duplicates(&draft.photos) {
        return Err(Error::Invalid("there are more than 10 photos, or one is there twice"));
    }
    Ok(Draft { text, context, ..draft })
}

fn check_stock(stock: &[Stock]) -> Result<()> {
    if stock.iter().any(|stock| stock.count > MAX_COUNT) {
        Err(Error::Invalid("the count is higher than 1,000,000"))
    } else if stock.len() > MAX_STOCK {
        Err(Error::Invalid("the item is in more than 50 places"))
    } else if has_duplicates(&Vec::from_iter(stock.iter().map(|stock| stock.place))) {
        Err(Error::Invalid("the same place is there twice"))
    } else {
        Ok(())
    }
}

/// Two places may have become the same one.
pub(crate) fn add_stock(all: &mut Vec<Stock>, new: Stock) {
    match all.iter_mut().find(|stock| stock.place == new.place) {
        Some(same) => same.count += new.count,
        None => all.push(new),
    }
}

fn has_duplicates<T: Eq + Hash>(values: &[T]) -> bool {
    let mut seen = HashSet::new();
    !values.iter().all(|value| seen.insert(value))
}

pub(crate) fn valid_text<'a>(text: &'a str, if_empty: &'static str) -> Result<&'a str> {
    let text = text.trim();
    if text.is_empty() { Err(Error::Invalid(if_empty)) } else { Ok(text) }
}
