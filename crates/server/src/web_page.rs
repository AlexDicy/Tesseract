use axum::Router;
use axum::http::header::{CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE};
use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use rust_embed::{EmbeddedFile, RustEmbed};
use tower_http::compression::CompressionLayer;

/// The result of `npm run build` in the `web` folder. A debug build reads it when it is needed.
#[derive(RustEmbed)]
#[folder = "../../web/dist"]
#[allow_missing = true]
struct Files;

const PAGE: &str = "index.html";
/// These files have a hash of their content in their names.
const ASSETS: &str = "assets/";
/// Programs look here for what a server supports. The page would confuse them.
const WELL_KNOWN: &str = ".well-known/";
/// Phones send here what someone shares with the installed app. The page's service worker receives
/// it, unless the browser has lost it. The page then asks to share again.
const SHARE: &str = "/share";
const ONLY_FROM_HERE: &str = "default-src 'none'; script-src 'self'; style-src 'self'; \
    img-src 'self' blob:; connect-src 'self'; manifest-src 'self'; base-uri 'none'; form-action 'self'; \
    frame-ancestors 'none'";

/// Everything outside the API.
pub fn router<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route(SHARE, get(answer).post(async || Redirect::to(SHARE)))
        .fallback_service(get(answer))
        .layer(CompressionLayer::new())
}

async fn answer(address: Uri) -> Response {
    let path = address.path().trim_start_matches('/');
    if let Some(file) = Files::get(path) {
        return send(path, file);
    }
    if path.starts_with(ASSETS) || path.starts_with(WELL_KNOWN) {
        return StatusCode::NOT_FOUND.into_response();
    }
    // The page itself knows which addresses exist.
    match Files::get(PAGE) {
        Some(file) => send(PAGE, file),
        None => (StatusCode::NOT_FOUND, "The web page was not built. See web/README.md.\n")
            .into_response(),
    }
}

fn send(path: &str, file: EmbeddedFile) -> Response {
    let is_permanent = path.starts_with(ASSETS);
    let cache = if is_permanent { "public, max-age=31536000, immutable" } else { "no-cache" };
    let headers = [
        (CONTENT_TYPE, file.metadata.mimetype()),
        (CACHE_CONTROL, cache),
        (CONTENT_SECURITY_POLICY, ONLY_FROM_HERE),
    ];
    (headers, file.data).into_response()
}
