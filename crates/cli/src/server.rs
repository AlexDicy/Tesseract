use std::io::IsTerminal;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use anyhow::{Context, Result};
use tesseract_core::Tesseract;
use tesseract_server::ProviderSettings;
use tesseract_transfer::Transfers;
use tokio::net::TcpListener;
use tokio::time::sleep;
use tracing_subscriber::EnvFilter;

use crate::arguments::{ProviderArguments, ServeArguments, Settings};
use crate::open::{Opened, secret};

const CLEANING_INTERVAL: Duration = Duration::from_secs(60 * 60);
/// For the vectors, without which search finds less.
const RETRY_INTERVAL: Duration = Duration::from_secs(10 * 60);
const HEALTH_TIME_LIMIT: Duration = Duration::from_secs(5);

pub async fn serve(settings: &Settings, arguments: ServeArguments) -> Result<()> {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn,tesseract=info"));
    let is_terminal = std::io::stdout().is_terminal();
    tracing_subscriber::fmt().with_env_filter(filter).with_ansi(is_terminal).init();
    tracing::info!("starting version {}", env!("CARGO_PKG_VERSION"));

    let address = settings.web_address.clone().context("set TESSERACT_WEB_ADDRESS")?;
    let provider = provider(arguments.provider)?;
    let opened = Opened::patiently(settings).await?;
    if let Some(backups) = opened.backups(&arguments.backup) {
        tokio::spawn(backups.run());
    }
    tokio::spawn(prepare_search(opened.tesseract.clone()));
    let transfers =
        Transfers::open(opened.tesseract.clone(), &settings.data_dir.join("transfers"))?;
    transfers.resume();
    tokio::spawn(clean_up(opened.tesseract.clone(), transfers.clone()));
    tokio::spawn(read_photos(opened.tesseract.clone()));

    let listener = TcpListener::bind(arguments.listen)
        .await
        .with_context(|| format!("could not listen on {}", arguments.listen))?;
    tracing::info!("listening on {} for {}", arguments.listen, address.origin());
    let router = tesseract_server::router(opened.tesseract, transfers, address, provider);
    tesseract_server::serve(listener, router).await?;
    tracing::info!("stopped");
    Ok(())
}

/// Never ends. In the background, so that people can sign in and read in the meantime.
async fn prepare_search(tesseract: Tesseract) {
    match tesseract.warm_up().await {
        Ok(()) => tracing::info!("search is ready"),
        Err(error) => tracing::error!(error = ?error, "search is not ready, and starts later"),
    }
    loop {
        let wait = match tesseract.refresh_embeddings().await {
            Ok(0) => CLEANING_INTERVAL,
            Ok(refreshed) => {
                tracing::info!(refreshed, "calculated missing vectors");
                CLEANING_INTERVAL
            }
            Err(error) => {
                tracing::error!(error = ?error, "could not calculate the missing vectors");
                RETRY_INTERVAL
            }
        };
        sleep(wait).await;
    }
}

/// Never ends. What fails is tried again with the next run.
async fn clean_up(tesseract: Tesseract, transfers: Transfers) {
    loop {
        match tesseract.delete_expired_trash().await {
            Ok(0) => {}
            Ok(deleted) => tracing::info!(deleted, "deleted old trash"),
            Err(error) => tracing::error!(error = ?error, "could not delete old trash"),
        }
        match tesseract.delete_unused_photos().await {
            Ok(0) => {}
            Ok(deleted) => tracing::info!(deleted, "deleted unused photos"),
            Err(error) => tracing::error!(error = ?error, "could not delete unused photos"),
        }
        match transfers.delete_old().await {
            Ok(0) => {}
            Ok(deleted) => tracing::info!(deleted, "deleted old exports and imports"),
            Err(error) => tracing::error!(error = ?error, "could not delete old exports"),
        }
        sleep(CLEANING_INTERVAL).await;
    }
}

/// Never ends. Also reads the photos from before Tesseract could do this.
async fn read_photos(tesseract: Tesseract) {
    let mut embedded = 0;
    loop {
        match tesseract.read_photos().await {
            Ok(0) => {}
            Ok(read) => tracing::info!(read, "read the codes in photos"),
            Err(error) => tracing::error!(error = ?error, "could not read the codes in a photo"),
        }
        let mut wait = CLEANING_INTERVAL;
        match tesseract.embed_photos().await {
            Ok(0) if embedded > 0 => {
                tracing::info!(embedded, "prepared photos for search");
                embedded = 0;
            }
            Ok(0) => {}
            Ok(more) => {
                embedded += more;
                continue;
            }
            Err(error) => {
                tracing::error!(error = ?error, "could not prepare a photo for search");
                wait = RETRY_INTERVAL;
            }
        }
        tokio::select! {
            () = tesseract.photo_arrived() => {}
            () = sleep(wait) => {}
        }
    }
}

fn provider(arguments: ProviderArguments) -> Result<Option<ProviderSettings>> {
    let Some(client_id) = arguments.provider_client_id else { return Ok(None) };
    let client_secret =
        secret(&arguments.provider_client_secret, &arguments.provider_client_secret_file)?
            .context("set TESSERACT_PROVIDER_CLIENT_SECRET")?;
    let (name, issuer) = (arguments.provider_name, arguments.provider_issuer);
    let settings = ProviderSettings::new(name, issuer, client_id, client_secret);
    Ok(Some(settings.context("TESSERACT_PROVIDER_ISSUER is not a web address")?))
}

pub fn check_health(mut listen: SocketAddr) -> Result<()> {
    if listen.ip().is_unspecified() {
        listen.set_ip(IpAddr::V4(Ipv4Addr::LOCALHOST));
    }
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(HEALTH_TIME_LIMIT))
        .proxy(None)
        .build()
        .new_agent();
    agent.get(format!("http://{listen}/api/health")).call()?;
    Ok(())
}
