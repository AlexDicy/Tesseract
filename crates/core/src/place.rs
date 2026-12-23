//! Houses, the rooms in them and the shelves in those.

use std::collections::{HashMap, HashSet};

use crate::service::valid_name;
use crate::{Error, PlaceId, RecordId, Result, Role, Tesseract, WorkspaceAccess};

/// Further away is somewhere else.
const NEARBY_KM: f64 = 1.0;
const EARTH_RADIUS_KM: f64 = 6_371.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub id: PlaceId,
    /// The place that this one is inside.
    pub parent: Option<PlaceId>,
    pub name: String,
    /// Only for places that are not inside another.
    pub location: Option<Location>,
}

/// Coordinates, rounded to about 100 metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Location {
    latitude: f64,
    longitude: f64,
}

impl Location {
    pub fn new(latitude: f64, longitude: f64) -> Result<Self> {
        if !((-90.0..=90.0).contains(&latitude) && (-180.0..=180.0).contains(&longitude)) {
            return Err(Error::Invalid("these are not coordinates"));
        }
        let round = |degrees: f64| (degrees * 1_000.0).round() / 1_000.0;
        Ok(Self { latitude: round(latitude), longitude: round(longitude) })
    }

    pub fn latitude(&self) -> f64 {
        self.latitude
    }

    pub fn longitude(&self) -> f64 {
        self.longitude
    }

    fn km_to(&self, other: &Self) -> f64 {
        let half_sine = |from: f64, to: f64| ((to - from).to_radians() / 2.0).sin().powi(2);
        let across = half_sine(self.longitude, other.longitude);
        let cosines = self.latitude.to_radians().cos() * other.latitude.to_radians().cos();
        let chord = half_sine(self.latitude, other.latitude) + cosines * across;
        2.0 * EARTH_RADIUS_KM * chord.sqrt().min(1.0).asin()
    }
}

/// All places of a workspace.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places(Vec<Place>);

impl Places {
    pub fn new(places: Vec<Place>) -> Self {
        Self(places)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Place> {
        self.0.iter()
    }

    pub fn get(&self, id: PlaceId) -> Option<&Place> {
        self.0.iter().find(|place| place.id == id)
    }

    /// The names from the outermost place to this one, such as house, room and shelf.
    pub fn path(&self, id: PlaceId) -> Vec<&str> {
        let mut path = Vec::from_iter(self.around(id).map(|place| place.name.as_str()));
        path.reverse();
        path
    }

    /// The place itself and everything that it is inside of, outermost last.
    fn around(&self, id: PlaceId) -> impl Iterator<Item = &Place> {
        std::iter::successors(self.get(id), |place| self.get(place.parent?))
    }

    /// The place itself and everything inside it.
    pub(crate) fn within(&self, id: PlaceId) -> Vec<PlaceId> {
        let mut found = vec![id];
        let mut checked = 0;
        while let Some(outer) = found.get(checked).copied() {
            let inside = self.0.iter().filter(|place| place.parent == Some(outer));
            found.extend(inside.map(|place| place.id));
            checked += 1;
        }
        found
    }

    fn nearest(&self, location: Location) -> Option<PlaceId> {
        self.0
            .iter()
            .filter_map(|place| Some((place.id, place.location?.km_to(&location))))
            .filter(|(_, distance)| *distance <= NEARBY_KM)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }
}

impl Tesseract {
    /// In order of their names.
    pub async fn places(&self, access: &WorkspaceAccess) -> Result<Places> {
        Ok(Places::new(self.storage.places(access.id()).await?))
    }

    /// Finds out which of the workspaces a place is in.
    pub async fn find_place<'a>(
        &self,
        accesses: &'a [WorkspaceAccess],
        id: PlaceId,
    ) -> Result<(&'a WorkspaceAccess, Place)> {
        for access in accesses {
            if let Some(place) = self.places(access).await?.get(id) {
                return Ok((access, place.clone()));
            }
        }
        Err(Error::NotFound("place"))
    }

    /// How many different items are in each place and in the places inside it. Leaves out places
    /// without any.
    pub async fn item_counts(&self, access: &WorkspaceAccess) -> Result<HashMap<PlaceId, usize>> {
        let places = self.places(access).await?;
        let ids = Vec::from_iter(places.iter().map(|place| place.id));
        let mut items: HashMap<PlaceId, HashSet<RecordId>> = HashMap::new();
        for (place, item) in self.storage.records_in_places(access.id(), &ids).await? {
            for outer in places.around(place) {
                items.entry(outer.id).or_default().insert(item);
            }
        }
        Ok(items.into_iter().map(|(place, items)| (place, items.len())).collect())
    }

    /// Can be repeated with the same id, like [`save`](Self::save).
    pub async fn add_place(&self, access: &WorkspaceAccess, place: Place) -> Result<Place> {
        access.require(Role::Editor)?;
        let place = Place { name: valid_name(&place.name)?, ..place };
        if place.parent.is_some() && place.location.is_some() {
            return Err(Error::Invalid("only the outermost place has a location"));
        }
        if self.storage.insert_place(access.id(), &place).await? {
            return Ok(place);
        }
        // Another workspace may use the id.
        let places = self.places(access).await?;
        places.get(place.id).cloned().ok_or(Error::AlreadyExists("place"))
    }

    /// Renames a place, or moves it with everything inside it.
    ///
    /// It loses its location when it moves into another place.
    pub async fn change_place(
        &self,
        access: &WorkspaceAccess,
        id: PlaceId,
        name: &str,
        parent: Option<PlaceId>,
    ) -> Result<Place> {
        let name = valid_name(name)?;
        self.update_place(access, id, |place| Place {
            name,
            parent,
            location: place.location.filter(|_| parent.is_none()),
            ..place
        })
        .await
    }

    pub async fn locate_place(
        &self,
        access: &WorkspaceAccess,
        id: PlaceId,
        location: Option<Location>,
    ) -> Result<Place> {
        self.update_place(access, id, |place| Place { location, ..place }).await
    }

    async fn update_place(
        &self,
        access: &WorkspaceAccess,
        id: PlaceId,
        change: impl FnOnce(Place) -> Place,
    ) -> Result<Place> {
        access.require(Role::Editor)?;
        let not_found = || Error::NotFound("place");
        let places = self.places(access).await?;
        let place = change(places.get(id).cloned().ok_or_else(not_found)?);
        if place.parent.is_some() && place.location.is_some() {
            return Err(Error::Invalid("only the outermost place has a location"));
        }
        let updated = self.storage.update_place(access.id(), &place).await?;
        updated.then_some(place).ok_or_else(not_found)
    }

    /// Fails if there is still something in the place.
    pub async fn remove_place(&self, access: &WorkspaceAccess, id: PlaceId) -> Result<()> {
        access.require(Role::Editor)?;
        let deleted = self.storage.delete_place(access.id(), id).await?;
        deleted.then_some(()).ok_or(Error::NotFound("place"))
    }

    /// The known house or other outermost place at a location.
    pub async fn place_at(
        &self,
        access: &WorkspaceAccess,
        location: Location,
    ) -> Result<Option<PlaceId>> {
        Ok(self.places(access).await?.nearest(location))
    }

    /// Finds a place by the names from the outermost one, and adds what is missing.
    pub async fn place_named(&self, access: &WorkspaceAccess, path: &[String]) -> Result<PlaceId> {
        let mut places = self.places(access).await?;
        let mut parent = None;
        for name in path {
            let name = valid_name(name)?;
            let is_same = |place: &&Place| {
                place.parent == parent && place.name.to_lowercase() == name.to_lowercase()
            };
            let found = places.iter().find(is_same).map(|place| place.id);
            parent = match found {
                Some(id) => Some(id),
                None => {
                    let new = Place { id: PlaceId::generate(), parent, name, location: None };
                    let added = self.add_place(access, new).await?;
                    places.0.push(added.clone());
                    Some(added.id)
                }
            };
        }
        parent.ok_or(Error::Invalid("the place has no name"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(latitude: f64, longitude: f64) -> Place {
        let location = Some(Location::new(latitude, longitude).unwrap());
        Place { id: PlaceId::generate(), parent: None, name: "House".to_owned(), location }
    }

    #[test]
    fn recognizes_the_nearest_site() {
        let [near, nearer, far] = [site(10.0, 20.0), site(10.005, 20.0), site(-10.0, 20.0)];
        let places = Places::new(vec![near, nearer.clone(), far]);
        let at = |latitude, longitude| places.nearest(Location::new(latitude, longitude).unwrap());
        assert_eq!(at(10.004, 20.001), Some(nearer.id));
        assert_eq!(at(10.02, 20.0), None);
    }

    #[test]
    fn recognizes_a_site_across_the_date_line() {
        let place = site(0.0, 179.999);
        let places = Places::new(vec![place.clone()]);
        assert_eq!(places.nearest(Location::new(0.0, -179.999).unwrap()), Some(place.id));
    }

    #[test]
    fn coordinates_are_rounded_and_valid() {
        assert_eq!(Location::new(1.23456, 2.0).unwrap().latitude(), 1.235);
        assert!(Location::new(91.0, 0.0).is_err());
        assert!(Location::new(f64::NAN, 0.0).is_err());
    }
}
