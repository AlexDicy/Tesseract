use std::io::IsTerminal;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use anyhow::{Context, Result};
use tesseract_core::Tesseract;
use tesseract_server::ProviderSettings;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use crate::arguments::{ProviderArguments, ServeArguments, Settings};
use crate::open::{Opened, secret};

const HEALTH_TIME_LIMIT: Duration = Duration::from_secs(5);

pub async fn serve(settings: &Settings, arguments: ServeArguments) -> Result<()> {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn,tesseract=info"));
    let is_terminal = std::io::stdout().is_terminal();
    tracing_subscriber::fmt().with_env_filter(filter).with_ansi(is_terminal).init();

    let address = settings.web_address.clone().context("set TESSERACT_WEB_ADDRESS")?;
    let provider = provider(arguments.provider)?;
    let opened = Opened::patiently(settings).await?;
    if let Some(backups) = opened.backups(settings, &arguments.backup)? {
        tokio::spawn(backups.run());
    }
    tokio::spawn(prepare_search(opened.tesseract.clone()));

    let listener = TcpListener::bind(arguments.listen)
        .await
        .with_context(|| format!("could not listen on {}", arguments.listen))?;
    tracing::info!("listening on {} for {}", arguments.listen, address.origin());
    let router = tesseract_server::router(opened.tesseract, address, provider);
    tesseract_server::serve(listener, router).await?;
    tracing::info!("stopped");
    Ok(())
}

/// In the background, so that people can sign in and read in the meantime.
async fn prepare_search(tesseract: Tesseract) {
    let prepared = async {
        tesseract.warm_up().await?;
        tesseract.refresh_embeddings().await
    };
    match prepared.await {
        Ok(refreshed) => tracing::info!(refreshed, "search is ready"),
        Err(error) => {
            let error = anyhow::Error::from(error);
            tracing::error!("search is not ready, and starts with the next request: {error:#}");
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
