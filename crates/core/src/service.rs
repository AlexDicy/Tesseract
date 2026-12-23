use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::Arc;

use time::OffsetDateTime;
use tokio::sync::Notify;

use crate::code::code_parts;
use crate::ranking::rank;
use crate::retry::retry;
use crate::secrets::find_secret;
use crate::words::{key_words, words};
use crate::{
    Draft, Embedder, Embedding, Error, LastChange, Member, Membership, PhotoFiles, PlaceId, Record,
    RecordId, RecordPosition, Result, Role, SearchHit, SearchIndex, Stock, Storage, User, Version,
    WordMatch, Workspace, WorkspaceAccess, WorkspaceId,
};

pub(crate) const FIRST_WORKSPACE: &str = "Personal";
const MAX_NAME_CHARS: usize = 64;
/// About as much as the embedding model can read.
const MAX_TEXT_CHARS: usize = 6_000;
const MAX_COUNT: u32 = 1_000_000;
const MAX_STOCK: usize = 50;
const MAX_PHOTOS: usize = 10;
const REFRESH_BATCH: u32 = 64;
/// In the search quality test, notes about the same thing reached 0.42 and most others less than
/// this. Showing one too many costs less than missing the right one.
const MIN_NOTE_SCORE: f32 = 0.35;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Note,
    Item,
}

/// Everything Tesseract can do, for the command line, the API and the MCP server.
#[derive(Clone)]
pub struct Tesseract {
    pub(crate) storage: Arc<dyn Storage>,
    embedder: Arc<dyn Embedder>,
    pub(crate) photos: Arc<dyn PhotoFiles>,
    /// Wakes the reader of codes.
    pub(crate) photo_arrived: Arc<Notify>,
}

impl Tesseract {
    pub fn new(
        storage: Arc<dyn Storage>,
        embedder: Arc<dyn Embedder>,
        photos: Arc<dyn PhotoFiles>,
    ) -> Self {
        Self { storage, embedder, photos, photo_arrived: Arc::default() }
    }

    /// Fails if the database cannot be reached.
    pub async fn check(&self) -> Result<()> {
        self.storage.ping().await
    }

    /// Can be repeated with the same id, like [`save`](Self::save).
    pub async fn create_workspace(
        &self,
        owner: &User,
        id: WorkspaceId,
        name: &str,
    ) -> Result<Membership> {
        let workspace = Workspace { id, name: valid_name(name)? };
        if self.storage.create_workspace(&workspace, owner.id).await? {
            return Ok(Membership { workspace, role: Role::Owner });
        }
        self.membership(owner, id).await?.ok_or(Error::AlreadyExists("workspace"))
    }

    pub async fn workspaces(&self, user: &User) -> Result<Vec<Membership>> {
        self.storage.memberships(user.id).await
    }

    pub async fn open_workspace(&self, user: &User, id: WorkspaceId) -> Result<WorkspaceAccess> {
        self.membership(user, id)
            .await?
            .map(|membership| WorkspaceAccess::new(membership.workspace, membership.role))
            .ok_or(Error::NotFound("workspace"))
    }

    /// Every workspace that the user may use, oldest first.
    pub async fn open_workspaces(&self, user: &User) -> Result<Vec<WorkspaceAccess>> {
        let open = |Membership { workspace, role }| WorkspaceAccess::new(workspace, role);
        Ok(self.workspaces(user).await?.into_iter().map(open).collect())
    }

    async fn membership(&self, user: &User, id: WorkspaceId) -> Result<Option<Membership>> {
        let workspaces = self.workspaces(user).await?;
        Ok(workspaces.into_iter().find(|membership| membership.workspace.id == id))
    }

    pub async fn members(&self, access: &WorkspaceAccess) -> Result<Vec<Member>> {
        self.storage.members(access.id()).await
    }

    /// Also changes the role of someone who already has access.
    pub async fn share_workspace(
        &self,
        access: &WorkspaceAccess,
        user: &User,
        role: Role,
    ) -> Result<()> {
        access.require(Role::Owner)?;
        self.require_not_owner(access, user).await?;
        self.storage.set_role(access.id(), user.id, role).await
    }

    pub async fn remove_member(&self, access: &WorkspaceAccess, user: &User) -> Result<()> {
        access.require(Role::Owner)?;
        self.require_not_owner(access, user).await?;
        self.storage.remove_member(access.id(), user.id).await
    }

    /// Otherwise a workspace could be left without an owner.
    async fn require_not_owner(&self, access: &WorkspaceAccess, user: &User) -> Result<()> {
        match self.membership(user, access.id()).await? {
            Some(Membership { role: Role::Owner, .. }) => {
                Err(Error::Invalid("an owner cannot be changed or removed"))
            }
            _ => Ok(()),
        }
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
        let text = searchable_text(&record.text, record.context.as_deref());
        let words = Vec::from_iter(words(&text));
        let vector = self.embedder.embed_record(&text).await?;
        let index = SearchIndex { words: &words, embedding: self.embedding(&vector) };
        self.storage.insert_record(access.id(), record, versions, index).await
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
        let text = searchable_text(&draft.text, draft.context.as_deref());
        let words = Vec::from_iter(words(&text));
        let vector = self.embedder.embed_record(&text).await?;
        let index = SearchIndex { words: &words, embedding: self.embedding(&vector) };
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
                .update_record(access.id(), &record, last_change, replaced.as_ref(), index)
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
                    let path = places.path(place).into_iter().map(str::to_owned);
                    stock.place = Some(self.place_named(to, &Vec::from_iter(path)).await?);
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

    /// Best first, from all of the workspaces together. There is always a best one, even if
    /// nothing answers the question.
    pub async fn search(
        &self,
        accesses: &[WorkspaceAccess],
        question: &str,
        limit: usize,
    ) -> Result<Vec<SearchHit>> {
        let question = valid_text(question, "the question is empty")?;
        if accesses.is_empty() {
            return Ok(Vec::new());
        }
        let vector = self.embedder.embed_question(question).await?;
        let workspaces = ids(accesses);
        let similarities = self.storage.similarities(&workspaces, self.embedding(&vector)).await?;
        let words = key_words(question);
        let mut matches = self.storage.word_matches(&workspaces, &words).await?;
        let mut place_matches = Vec::new();
        for access in accesses {
            place_matches.extend(self.place_matches(access, &words).await?);
        }
        let parts = code_parts(question);
        let folded = Vec::from_iter(parts.iter().map(|part| part.folded.clone()));
        let mut code_matches = HashSet::new();
        for WordMatch { word, record } in self.storage.code_matches(&workspaces, &folded).await? {
            match parts.iter().find(|part| part.folded == word) {
                Some(part) if part.is_clear => _ = code_matches.insert(record),
                Some(part) => matches.push(WordMatch { word: part.word.clone(), record }),
                None => {}
            }
        }
        let record_count = self.storage.count_records(&workspaces).await?;

        let mut best =
            rank(&similarities, &words, &matches, &place_matches, &code_matches, record_count);
        best.truncate(limit);
        self.hits(&workspaces, best).await
    }

    /// The items that are most like a new one with this name, from all of the workspaces together.
    /// As with [`search`](Self::search), the best one may still be something else.
    ///
    /// Places are left out, because the same thing may be anywhere.
    pub async fn similar_items(
        &self,
        accesses: &[WorkspaceAccess],
        name: &str,
        limit: usize,
    ) -> Result<Vec<SearchHit>> {
        let name = valid_text(name, "the name is empty")?;
        self.similar(accesses, name, Kind::Item, limit).await
    }

    /// The notes that may be about the same thing as a new one, from all of the workspaces
    /// together. Leaves out those that are clearly about something else.
    pub async fn similar_notes(
        &self,
        accesses: &[WorkspaceAccess],
        text: &str,
        limit: usize,
    ) -> Result<Vec<SearchHit>> {
        let text = valid_text(text, "the text is empty")?;
        let mut hits = self.similar(accesses, text, Kind::Note, limit).await?;
        hits.retain(|hit| hit.score >= MIN_NOTE_SCORE);
        Ok(hits)
    }

    async fn similar(
        &self,
        accesses: &[WorkspaceAccess],
        text: &str,
        kind: Kind,
        limit: usize,
    ) -> Result<Vec<SearchHit>> {
        if accesses.is_empty() {
            return Ok(Vec::new());
        }
        let workspaces = ids(accesses);
        let items = self.storage.items(&workspaces).await?;
        let is_kind = |record: &RecordId| items.contains(record) == (kind == Kind::Item);
        // As a question, because comparing two records found fewer of the right ones.
        let vector = self.embedder.embed_question(text).await?;
        let mut similarities =
            self.storage.similarities(&workspaces, self.embedding(&vector)).await?;
        similarities.retain(|similarity| is_kind(&similarity.record));
        let words = key_words(text);
        let mut matches = self.storage.word_matches(&workspaces, &words).await?;
        matches.retain(|word| is_kind(&word.record));

        let no_codes = HashSet::new();
        let count = similarities.len() as u64;
        let mut best = rank(&similarities, &words, &matches, &[], &no_codes, count);
        best.truncate(limit);
        self.hits(&workspaces, best).await
    }

    async fn hits(
        &self,
        workspaces: &[WorkspaceId],
        best: Vec<(RecordId, f32)>,
    ) -> Result<Vec<SearchHit>> {
        let ids: Vec<RecordId> = best.iter().map(|(id, _)| *id).collect();
        let records = self.storage.records(workspaces, &ids).await?;
        let mut records: HashMap<RecordId, Record> =
            records.into_iter().map(|record| (record.id, record)).collect();
        Ok(best
            .into_iter()
            .filter_map(|(id, score)| {
                let record = records.remove(&id)?;
                Some(SearchHit { record, score })
            })
            .collect())
    }

    /// The items in places whose names, or those of the places around them, contain the words.
    ///
    /// Looked up while searching, so that renaming or moving a place changes no records.
    async fn place_matches(
        &self,
        access: &WorkspaceAccess,
        key_words: &[String],
    ) -> Result<Vec<WordMatch>> {
        let places = self.places(access).await?;
        let mut words_by_place = HashMap::new();
        for place in places.iter() {
            let mut found = words(&places.path(place.id).join(" "));
            found.retain(|word| key_words.contains(word));
            if !found.is_empty() {
                words_by_place.insert(place.id, found);
            }
        }
        let ids = Vec::from_iter(words_by_place.keys().copied());
        let items = self.storage.records_in_places(access.id(), &ids).await?;
        Ok(items
            .into_iter()
            .flat_map(|(place, record)| {
                words_by_place[&place]
                    .iter()
                    .map(move |word| WordMatch { word: word.clone(), record })
            })
            .collect())
    }

    /// Loads the model, so that the first person does not have to wait for it.
    pub async fn warm_up(&self) -> Result<()> {
        retry(|| self.embedder.embed_question("ready?")).await?;
        Ok(())
    }

    /// Moves every record to the current model, and returns how many needed a new vector.
    ///
    /// Can be interrupted and started again. The old vectors stay until the new ones are complete.
    pub async fn refresh_embeddings(&self) -> Result<usize> {
        let model = self.embedder.model();
        let mut refreshed = 0;
        loop {
            let records =
                retry(|| self.storage.records_without_embedding(model, REFRESH_BATCH)).await?;
            if records.is_empty() {
                retry(|| self.storage.delete_other_embeddings(model)).await?;
                return Ok(refreshed);
            }
            for record in &records {
                let text = searchable_text(&record.text, record.context.as_deref());
                let vector = self.embedder.embed_record(&text).await?;
                retry(|| self.storage.set_embedding(record, self.embedding(&vector))).await?;
            }
            refreshed += records.len();
        }
    }

    fn embedding<'a>(&'a self, vector: &'a [f32]) -> Embedding<'a> {
        Embedding { model: self.embedder.model(), vector }
    }
}

pub(crate) fn ids(accesses: &[WorkspaceAccess]) -> Vec<WorkspaceId> {
    accesses.iter().map(WorkspaceAccess::id).collect()
}

/// In microseconds, which every database can keep.
pub(crate) fn now() -> OffsetDateTime {
    OffsetDateTime::now_utc().truncate_to_microsecond()
}

/// One vector for text and context together finds more than one for each.
fn searchable_text(text: &str, context: Option<&str>) -> String {
    match context {
        Some(context) => format!("{}. {context}", text.trim_end_matches('.')),
        None => text.to_owned(),
    }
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

fn valid_text<'a>(text: &'a str, if_empty: &'static str) -> Result<&'a str> {
    let text = text.trim();
    if text.is_empty() { Err(Error::Invalid(if_empty)) } else { Ok(text) }
}
