//! The REST API, described in `docs/api.md` and `docs/openapi.json`, the MCP server and the web
//! page.

mod attempts;
mod error;
mod mcp;
mod oauth;
mod passkeys;
mod provider;
mod routes;
mod session;
mod web_address;
mod web_page;

use std::sync::Arc;
use std::time::Duration;

use axum::extract::{FromRef, Request, State};
use axum::http::header::{CACHE_CONTROL, HeaderValue, ORIGIN, X_CONTENT_TYPE_OPTIONS};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{any, get};
use axum::{Json, Router};
use serde_json::Value;
use tesseract_core::Tesseract;
use tesseract_transfer::Transfers;
use tokio::net::TcpListener;
use tokio::signal;
use tower_http::set_header::SetResponseHeaderLayer;
use utoipa::openapi::OpenApi;

pub use crate::provider::ProviderSettings;
pub use crate::web_address::WebAddress;

use crate::error::{ApiError, Result};
use crate::oauth::OAuth;
use crate::passkeys::Passkeys;
use crate::provider::Provider;

/// Enough for the longest note on a slow machine.
const TIME_LIMIT: Duration = Duration::from_secs(45);

#[derive(Clone)]
struct App {
    tesseract: Tesseract,
    transfers: Transfers,
    address: WebAddress,
    passkeys: Arc<Passkeys>,
    provider: Option<Arc<Provider>>,
    oauth: Arc<OAuth>,
}

impl FromRef<App> for Tesseract {
    fn from_ref(app: &App) -> Self {
        app.tesseract.clone()
    }
}

impl FromRef<App> for Transfers {
    fn from_ref(app: &App) -> Self {
        app.transfers.clone()
    }
}

/// Everything the server answers.
pub fn router(
    tesseract: Tesseract,
    transfers: Transfers,
    address: WebAddress,
    provider: Option<ProviderSettings>,
) -> Router {
    let app = App {
        tesseract,
        transfers,
        passkeys: Arc::new(Passkeys::new(&address)),
        provider: provider.map(|settings| Arc::new(Provider::new(settings, &address))),
        oauth: Arc::new(OAuth::new(&address)),
        address,
    };
    let (api, _) = routes::all().split_for_parts();
    api.route(mcp::PATH, any(mcp::answer))
        .route(oauth::RESOURCE_METADATA, get(resource_metadata))
        .route(oauth::SERVER_METADATA, get(server_metadata))
        .route("/api/{*unknown}", any(async || ApiError::NotFound))
        .method_not_allowed_fallback(async || ApiError::NotFound)
        .layer(middleware::from_fn(limit_time))
        .layer(middleware::from_fn_with_state(app.clone(), refuse_other_websites))
        .layer(SetResponseHeaderLayer::if_not_present(
            CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
        .merge(web_page::router())
        .layer(SetResponseHeaderLayer::overriding(
            X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .with_state(app)
}

pub fn openapi() -> OpenApi {
    routes::all().into_openapi()
}

/// Runs until the process is asked to stop, then finishes the open requests.
pub async fn serve(listener: TcpListener, router: Router) -> std::io::Result<()> {
    axum::serve(listener, router).with_graceful_shutdown(stop_requested()).await
}

async fn stop_requested() {
    let interrupted = async { signal::ctrl_c().await.expect("the signal can be received") };
    #[cfg(unix)]
    let terminated = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("the signal can be received")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminated = std::future::pending::<()>();
    tokio::select! {
        () = interrupted => {}
        () = terminated => {}
    }
}

async fn resource_metadata(State(app): State<App>) -> Json<Value> {
    Json(app.oauth.resource_metadata())
}

async fn server_metadata(State(app): State<App>) -> Json<Value> {
    Json(app.oauth.server_metadata())
}

async fn limit_time(request: Request, next: Next) -> Result<Response> {
    tokio::time::timeout(TIME_LIMIT, next.run(request)).await.map_err(|_| ApiError::Unavailable)
}

/// Browsers say which website a request comes from, unless it only reads.
async fn refuse_other_websites(
    State(app): State<App>,
    request: Request,
    next: Next,
) -> Result<Response> {
    let origin = request.headers().get(ORIGIN);
    if !request.method().is_safe() && origin.is_some_and(|origin| origin != app.address.origin()) {
        return Err(ApiError::OtherWebsite);
    }
    Ok(next.run(request).await)
}
