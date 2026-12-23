use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tesseract_core::{Tesseract, User, UserId};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::extract::{Json as Body, Path};
use crate::App;
use crate::error::Result;
use crate::session::Administrator;

/// Someone with an account here
#[derive(Serialize, ToSchema)]
pub struct Person {
    id: Uuid,
    name: String,
    is_administrator: bool,
    /// False until they have used their first invitation
    can_sign_in: bool,
    /// Until when their unused invitation is valid, if they have one
    #[serde(with = "time::serde::rfc3339::option")]
    invited_until: Option<OffsetDateTime>,
}

#[derive(Deserialize, ToSchema)]
pub struct NewPerson {
    /// A new UUID, version 7, so that a repeated request does not add a second person
    id: Uuid,
    #[schema(max_length = 64)]
    name: String,
}

/// Whoever has the link can sign in as this person
#[derive(Serialize, ToSchema)]
pub struct InvitationLink {
    user_name: String,
    /// Works once. It cannot be shown again
    link: String,
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

impl From<tesseract_core::Person> for Person {
    fn from(person: tesseract_core::Person) -> Self {
        Self {
            id: person.user.id.0,
            name: person.user.name,
            is_administrator: person.is_administrator,
            can_sign_in: person.can_sign_in,
            invited_until: person.invited_until,
        }
    }
}

/// List everyone with an account, by name
///
/// Only for administrators, like everything about people.
#[utoipa::path(get, path = "/api/people", tag = "people",
    responses((status = OK, body = Vec<Person>)))]
pub async fn list(
    State(tesseract): State<Tesseract>,
    _: Administrator,
) -> Result<Json<Vec<Person>>> {
    let people = tesseract.people().await?;
    Ok(Json(people.into_iter().map(Into::into).collect()))
}

/// Add a person and get their invitation
///
/// Can be repeated with the same id and name, which replaces the link.
#[utoipa::path(post, path = "/api/people", tag = "people",
    request_body = NewPerson,
    responses((status = OK, body = InvitationLink)))]
pub async fn add(
    State(app): State<App>,
    _: Administrator,
    Body(NewPerson { id, name }): Body<NewPerson>,
) -> Result<Json<InvitationLink>> {
    let user = app.tesseract.create_user_with_id(UserId(id), &name).await?;
    invitation_link(&app, &user).await
}

/// Get a new invitation for someone, such as after they lost their passkeys
///
/// Replaces their earlier link. Their ways to sign in stay.
#[utoipa::path(post, path = "/api/people/{user_id}/invitation", tag = "people",
    params(("user_id" = Uuid, Path)),
    responses((status = OK, body = InvitationLink)))]
pub async fn invite(
    State(app): State<App>,
    _: Administrator,
    Path(id): Path<Uuid>,
) -> Result<Json<InvitationLink>> {
    let user = app.tesseract.user(UserId(id)).await?;
    invitation_link(&app, &user).await
}

/// Withdraw the invitation of someone who has never signed in
///
/// Their account is deleted. Fails if they have signed in or saved something.
#[utoipa::path(delete, path = "/api/people/{user_id}", tag = "people",
    params(("user_id" = Uuid, Path)),
    responses((status = NO_CONTENT, description = "Withdrawn")))]
pub async fn withdraw(
    State(tesseract): State<Tesseract>,
    _: Administrator,
    Path(id): Path<Uuid>,
) -> Result<StatusCode> {
    let user = tesseract.user(UserId(id)).await?;
    tesseract.withdraw_invitation(&user).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn invitation_link(app: &App, user: &User) -> Result<Json<InvitationLink>> {
    let (token, invitation) = app.tesseract.invite(user).await?;
    Ok(Json(InvitationLink {
        user_name: invitation.user.name,
        link: app.address.invitation_link(&token),
        expires_at: invitation.expires_at,
    }))
}
