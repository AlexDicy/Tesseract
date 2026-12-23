//! What records said before they were changed.

use crate::{
    Draft, Error, PastPlace, PastStock, Record, RecordId, Result, Role, Stock, Tesseract, Version,
    VersionId, WorkspaceAccess,
};

impl Tesseract {
    /// Newest first, without what the record says now.
    pub async fn versions(&self, access: &WorkspaceAccess, id: RecordId) -> Result<Vec<Version>> {
        self.record(access, id).await?;
        self.storage.versions(id).await
    }

    /// Changes a record back to an earlier version. What it says now becomes one as well, and its
    /// photos stay as they are.
    ///
    /// An item returns to the places it was in, which are added again if they were removed.
    pub async fn restore_version(
        &self,
        access: &WorkspaceAccess,
        id: RecordId,
        version: VersionId,
    ) -> Result<Record> {
        access.require(Role::Editor)?;
        let photos = self.record(access, id).await?.photos;
        let versions = self.storage.versions(id).await?;
        let found = versions.into_iter().find(|earlier| earlier.id == version);
        let Version { text, context, stock, .. } = found.ok_or(Error::NotFound("version"))?;
        let stock = self.present_stock(access, stock).await?;
        self.update(access, id, Draft { text, context, stock, photos }).await
    }

    /// What a change replaces. Nothing if it only affects photos.
    pub(crate) async fn replaced_version(
        &self,
        access: &WorkspaceAccess,
        before: &Record,
        draft: &Draft,
    ) -> Result<Option<Version>> {
        let Record { text, context, stock, updated_at, .. } = before;
        if (text, context, stock) == (&draft.text, &draft.context, &draft.stock) {
            return Ok(None);
        }
        let places = self.places(access).await?;
        let past_place = |id| {
            let path = places.path(id).into_iter().map(str::to_owned).collect();
            PastPlace { id, path }
        };
        let stock = stock
            .iter()
            .map(|&Stock { count, place }| PastStock { count, place: place.map(past_place) });
        Ok(Some(Version {
            id: VersionId::generate(),
            text: text.clone(),
            context: context.clone(),
            stock: stock.collect(),
            saved_at: *updated_at,
        }))
    }

    async fn present_stock(
        &self,
        access: &WorkspaceAccess,
        past: Vec<PastStock>,
    ) -> Result<Vec<Stock>> {
        let places = self.places(access).await?;
        let mut stock: Vec<Stock> = Vec::new();
        for PastStock { count, place } in past {
            let place = match place {
                Some(place) if places.get(place.id).is_some() => Some(place.id),
                Some(place) => Some(self.place_named(access, &place.path).await?),
                None => None,
            };
            // Another place may have taken the name of a removed one.
            match stock.iter_mut().find(|stock| stock.place == place) {
                Some(same) => same.count += count,
                None => stock.push(Stock { count, place }),
            }
        }
        Ok(stock)
    }
}
