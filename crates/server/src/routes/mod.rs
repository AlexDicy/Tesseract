mod access_tokens;
mod account;
mod codes;
mod exports;
mod extract;
mod imports;
mod oauth;
mod page;
mod people;
mod photos;
mod places;
mod records;
mod sign_in;
mod sign_ins;
mod trash;
mod versions;
mod workspaces;

use tower_http::compression::CompressionLayer;
use utoipa::openapi::security::{ApiKey, ApiKeyValue, SecurityScheme};
use utoipa::openapi::{Ref, RefOr, ResponseBuilder, content::ContentBuilder};
use utoipa::{Modify, OpenApi};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::App;
use crate::error::ErrorBody;

/// Endpoints need a session unless they say `security(())`.
#[derive(OpenApi)]
#[openapi(
    info(title = "Tesseract", description = "See api.md for how to use it."),
    components(schemas(ErrorBody)),
    modifiers(&SessionCookie),
    security(("session" = [])),
)]
struct Description;

pub fn all() -> OpenApiRouter<App> {
    let mut router = OpenApiRouter::with_openapi(Description::openapi())
        .routes(routes!(account::health))
        .routes(routes!(account::version))
        .routes(routes!(sign_in::options))
        .routes(routes!(sign_in::start_passkey))
        .routes(routes!(sign_in::finish_passkey))
        .routes(routes!(sign_in::start_provider))
        .routes(routes!(sign_in::finish_provider))
        .routes(routes!(sign_in::sign_out))
        .routes(routes!(sign_ins::invitation))
        .routes(routes!(sign_ins::list))
        .routes(routes!(sign_ins::start_passkey))
        .routes(routes!(sign_ins::add_passkey))
        .routes(routes!(sign_ins::start_provider))
        .routes(routes!(sign_ins::remove))
        .routes(routes!(account::me, account::rename))
        .routes(routes!(account::sessions))
        .routes(routes!(account::end_session))
        .routes(routes!(people::list, people::add))
        .routes(routes!(people::invite))
        .routes(routes!(people::withdraw))
        .routes(routes!(workspaces::list, workspaces::create))
        .routes(routes!(workspaces::members, workspaces::share))
        .routes(routes!(workspaces::remove_member))
        .routes(routes!(access_tokens::list))
        .routes(routes!(access_tokens::create))
        .routes(routes!(access_tokens::set_rights))
        .routes(routes!(access_tokens::delete))
        .routes(routes!(oauth::read))
        .routes(routes!(oauth::allow))
        .routes(routes!(oauth::register))
        .routes(routes!(oauth::tokens))
        .routes(routes!(records::list, records::save))
        .routes(routes!(records::read, records::update, records::delete))
        .routes(routes!(records::move_to))
        .routes(routes!(records::search_all))
        .routes(routes!(records::search))
        .routes(routes!(records::similar_items))
        .routes(routes!(records::similar_notes))
        .routes(routes!(versions::list))
        .routes(routes!(versions::restore))
        .routes(routes!(codes::list))
        .routes(routes!(codes::remove))
        .routes(routes!(trash::list))
        .routes(routes!(trash::restore))
        .routes(routes!(trash::delete))
        .routes(routes!(places::list, places::add))
        .routes(routes!(places::change, places::remove))
        .routes(routes!(places::set_location, places::forget_location))
        .routes(routes!(places::at_location))
        .routes(routes!(places::item_counts))
        .routes(routes!(places::find))
        .routes(routes!(photos::start))
        .routes(routes!(photos::receive))
        .routes(routes!(photos::finish))
        .routes(routes!(photos::show))
        .routes(routes!(exports::read, exports::start))
        .routes(routes!(exports::delete))
        .routes(routes!(exports::download))
        .routes(routes!(imports::read, imports::start))
        .routes(routes!(imports::delete))
        .routes(routes!(imports::receive))
        .routes(routes!(imports::import))
        .routes(routes!(imports::retry))
        .merge(for_copies());
    complete(router.get_openapi_mut());
    router
}

/// Compressed, because phones ask often and the answers can be long.
fn for_copies() -> OpenApiRouter<App> {
    OpenApiRouter::new()
        .routes(routes!(records::last_changes, records::read_several))
        .layer(CompressionLayer::new())
}

struct SessionCookie;

impl Modify for SessionCookie {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let cookie = ApiKey::Cookie(ApiKeyValue::new("__Host-session"));
        let components = openapi.components.get_or_insert_default();
        components.add_security_scheme("session", SecurityScheme::ApiKey(cookie));
    }
}

/// Adds what is the same everywhere, and removes names and a licence that were filled in for us.
fn complete(openapi: &mut utoipa::openapi::OpenApi) {
    openapi.info.license = None;
    // Every endpoint can fail in the same ways.
    let error = ResponseBuilder::new()
        .description("The request failed")
        .content(
            "application/json",
            ContentBuilder::new().schema(Some(Ref::from_schema_name("Error"))).build(),
        )
        .build();
    let operations = openapi.paths.paths.values_mut().flat_map(|path| {
        [&mut path.get, &mut path.post, &mut path.put, &mut path.delete].into_iter().flatten()
    });
    for operation in operations {
        // Taken from the functions, which are not unique.
        operation.operation_id = None;
        operation.responses.responses.insert("default".to_owned(), RefOr::T(error.clone()));
    }
}
