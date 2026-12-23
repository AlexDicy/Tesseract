use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tesseract_core::{PlaceId, Tesseract};
use utoipa::ToSchema;
use uuid::Uuid;

use super::extract::{InWorkspace, Json as Body, Path};
use crate::error::Result;

/// A house, a room, a shelf, or anything else that things are in
#[derive(Serialize, ToSchema)]
pub struct Place {
    id: Uuid,
    /// The place that this one is inside
    parent_id: Option<Uuid>,
    name: String,
    /// Whether it can be recognized by its location. The coordinates stay on the server
    has_location: bool,
}

impl From<tesseract_core::Place> for Place {
    fn from(place: tesseract_core::Place) -> Self {
        Self {
            id: place.id.0,
            parent_id: place.parent.map(|parent| parent.0),
            name: place.name,
            has_location: place.location.is_some(),
        }
    }
}

#[derive(Deserialize, ToSchema)]
pub struct NewPlace {
    /// A new UUID, version 7, so that a repeated request does not add a second place
    id: Uuid,
    #[serde(flatten)]
    change: PlaceChange,
    /// Only for a place that is not inside another
    location: Option<Location>,
}

#[derive(Deserialize, ToSchema)]
pub struct PlaceChange {
    #[schema(max_length = 64)]
    name: String,
    parent_id: Option<Uuid>,
}

/// Rounded to about 100 metres before it is used
#[derive(Deserialize, ToSchema)]
pub struct Location {
    #[schema(minimum = -90, maximum = 90)]
    latitude: f64,
    #[schema(minimum = -180, maximum = 180)]
    longitude: f64,
}

impl TryFrom<Location> for tesseract_core::Location {
    type Error = tesseract_core::Error;

    fn try_from(Location { latitude, longitude }: Location) -> tesseract_core::Result<Self> {
        Self::new(latitude, longitude)
    }
}

#[derive(Serialize, ToSchema)]
pub struct KnownPlace {
    /// Null if no known place is near
    place_id: Option<Uuid>,
}

#[derive(Deserialize)]
pub struct PlacePath {
    place_id: Uuid,
}

/// List all places, in order of their names
#[utoipa::path(get, path = "/api/workspaces/{workspace_id}/places", tag = "places",
    params(("workspace_id" = Uuid, Path)),
    responses((status = OK, body = Vec<Place>)))]
pub async fn list(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
) -> Result<Json<Vec<Place>>> {
    let places = tesseract.places(&access).await?;
    Ok(Json(places.iter().cloned().map(Into::into).collect()))
}

/// Add a place
///
/// Can be repeated with the same id, which returns the place that is already there. Two places
/// next to each other cannot have the same name.
#[utoipa::path(post, path = "/api/workspaces/{workspace_id}/places", tag = "places",
    params(("workspace_id" = Uuid, Path)),
    request_body = NewPlace,
    responses((status = OK, body = Place)))]
pub async fn add(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Body(NewPlace { id, change, location }): Body<NewPlace>,
) -> Result<Json<Place>> {
    let place = tesseract_core::Place {
        id: PlaceId(id),
        parent: change.parent_id.map(PlaceId),
        name: change.name,
        location: location.map(TryInto::try_into).transpose()?,
    };
    Ok(Json(tesseract.add_place(&access, place).await?.into()))
}

/// Rename a place, or move it with everything inside it
///
/// It forgets its location when it moves into another place.
#[utoipa::path(put, path = "/api/workspaces/{workspace_id}/places/{place_id}", tag = "places",
    params(("workspace_id" = Uuid, Path), ("place_id" = Uuid, Path)),
    request_body = PlaceChange,
    responses((status = OK, body = Place)))]
pub async fn change(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(PlacePath { place_id }): Path<PlacePath>,
    Body(PlaceChange { name, parent_id }): Body<PlaceChange>,
) -> Result<Json<Place>> {
    let parent = parent_id.map(PlaceId);
    Ok(Json(tesseract.change_place(&access, PlaceId(place_id), &name, parent).await?.into()))
}

/// Remove an empty place
#[utoipa::path(delete, path = "/api/workspaces/{workspace_id}/places/{place_id}", tag = "places",
    params(("workspace_id" = Uuid, Path), ("place_id" = Uuid, Path)),
    responses((status = NO_CONTENT, description = "Removed")))]
pub async fn remove(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(PlacePath { place_id }): Path<PlacePath>,
) -> Result<StatusCode> {
    tesseract.remove_place(&access, PlaceId(place_id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Remember where a place is, so that it can be recognized
///
/// Only for a place that is not inside another.
#[utoipa::path(put, path = "/api/workspaces/{workspace_id}/places/{place_id}/location",
    tag = "places",
    params(("workspace_id" = Uuid, Path), ("place_id" = Uuid, Path)),
    request_body = Location,
    responses((status = OK, body = Place)))]
pub async fn set_location(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(PlacePath { place_id }): Path<PlacePath>,
    Body(location): Body<Location>,
) -> Result<Json<Place>> {
    let location = Some(location.try_into()?);
    Ok(Json(tesseract.locate_place(&access, PlaceId(place_id), location).await?.into()))
}

/// Forget where a place is
#[utoipa::path(delete, path = "/api/workspaces/{workspace_id}/places/{place_id}/location",
    tag = "places",
    params(("workspace_id" = Uuid, Path), ("place_id" = Uuid, Path)),
    responses((status = OK, body = Place)))]
pub async fn forget_location(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Path(PlacePath { place_id }): Path<PlacePath>,
) -> Result<Json<Place>> {
    Ok(Json(tesseract.locate_place(&access, PlaceId(place_id), None).await?.into()))
}

/// Find the known place at a location
///
/// It is the nearest within a kilometre, and never one inside another place. It is a POST
/// request to keep the location out of the logs of proxies.
#[utoipa::path(post, path = "/api/workspaces/{workspace_id}/place-at-location", tag = "places",
    params(("workspace_id" = Uuid, Path)),
    request_body = Location,
    responses((status = OK, body = KnownPlace)))]
pub async fn at_location(
    State(tesseract): State<Tesseract>,
    InWorkspace(access): InWorkspace,
    Body(location): Body<Location>,
) -> Result<Json<KnownPlace>> {
    let place = tesseract.place_at(&access, location.try_into()?).await?;
    Ok(Json(KnownPlace { place_id: place.map(|place| place.0) }))
}
