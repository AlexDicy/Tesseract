//! The id of an app is the address of a document in which it describes itself:
//! <https://datatracker.ietf.org/doc/draft-ietf-oauth-client-id-metadata-document/>
//!
//! Some apps, such as Gemini and Mistral, can only register instead. Their id then is the
//! description itself, so that nothing has to be stored for apps that nobody allows.

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;

use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use tesseract_core::Error;
use tokio::task::spawn_blocking;
use ureq::Agent;
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use url::{Host, Url};
use utoipa::ToSchema;

use crate::error::{ApiError, Result};

const REQUEST_TIME_LIMIT: Duration = Duration::from_secs(8);
const MAX_DOCUMENT_BYTES: u64 = 16 * 1024;
const MAX_NAME_CHARS: usize = 64;
const REGISTERED: &str = "registered:";
/// The id becomes part of addresses, and some programs only accept 2,000 characters there.
const MAX_REGISTERED_ID: usize = 1_200;

/// An app that wants access.
pub struct Client {
    pub id: String,
    /// What the app calls itself. Anyone can choose any name.
    pub name: String,
    /// The website that vouches for the app.
    pub website: String,
    pub redirect: Url,
}

impl Client {
    /// Any program on the computer can pretend to be such an app.
    pub fn is_local(&self) -> bool {
        is_loopback(&self.redirect)
    }
}

#[derive(Deserialize)]
struct Document {
    client_id: String,
    #[serde(flatten)]
    metadata: ClientMetadata,
}

/// What an app says about itself
#[derive(Serialize, Deserialize, ToSchema)]
pub struct ClientMetadata {
    #[serde(default)]
    pub client_name: String,
    /// https, or http to a program on the person's computer
    pub redirect_uris: Vec<String>,
}

/// Returns the id, or none if we would never send anyone back to the app.
pub fn register(metadata: &ClientMetadata) -> Option<String> {
    let is_usable =
        |uri: &String| Url::parse(uri).is_ok_and(|redirect| metadata.allows(uri, &redirect));
    if !metadata.redirect_uris.iter().any(is_usable) {
        return None;
    }
    let metadata = serde_json::to_vec(metadata).ok()?;
    let id = format!("{REGISTERED}{}", BASE64_URL_SAFE_NO_PAD.encode(metadata));
    (id.len() <= MAX_REGISTERED_ID).then_some(id)
}

fn registered(id: &str) -> Option<ClientMetadata> {
    let metadata = BASE64_URL_SAFE_NO_PAD.decode(id.strip_prefix(REGISTERED)?).ok()?;
    serde_json::from_slice(&metadata).ok()
}

pub struct Clients {
    http: Agent,
    allows_local: bool,
}

impl Clients {
    /// `allows_local` is for trying out Tesseract and apps on the same computer.
    pub fn new(allows_local: bool) -> Self {
        let config = Agent::config_builder()
            .timeout_global(Some(REQUEST_TIME_LIMIT))
            .http_status_as_error(false)
            .https_only(!allows_local)
            .max_redirects(0)
            .build();
        let http = if allows_local {
            config.new_agent()
        } else {
            Agent::with_parts(config, DefaultConnector::default(), OnlyPublic::default())
        };
        Self { http, allows_local }
    }

    pub async fn find(&self, id: &str, redirect_uri: &str) -> Result<Client> {
        let (website, metadata) = match registered(id) {
            Some(metadata) => (None, metadata),
            None => {
                let address = self.address(id).ok_or_else(|| invalid("the app has no valid id"))?;
                let website = address.host_str().unwrap_or_default().to_owned();
                (Some(website), self.document(id).await?)
            }
        };
        let redirect = Url::parse(redirect_uri)
            .ok()
            .filter(|redirect| metadata.allows(redirect_uri, redirect))
            .ok_or_else(|| invalid("the app's description does not match its request"))?;
        // Only the address that gets the answer tells who has registered.
        let website = website.unwrap_or_else(|| redirect.host_str().unwrap_or_default().to_owned());
        let name = metadata.client_name.chars().filter(|char| !char.is_control());
        let name = name.take(MAX_NAME_CHARS).collect::<String>().trim().to_owned();
        let name = if name.is_empty() { website.clone() } else { name };
        Ok(Client { id: id.to_owned(), name, website, redirect })
    }

    fn address(&self, id: &str) -> Option<Url> {
        let url = Url::parse(id).ok()?;
        let is_secure = url.scheme() == "https" || (self.allows_local && is_loopback(&url));
        let is_plain =
            url.username().is_empty() && url.password().is_none() && url.fragment().is_none();
        // Two spellings of an address would be two apps.
        (is_secure && is_plain && url.path() != "/" && url.as_str() == id).then_some(url)
    }

    async fn document(&self, address: &str) -> Result<ClientMetadata> {
        let request = self.http.get(address).header("Accept", "application/json");
        let answer = spawn_blocking(move || {
            let mut response = request.call()?;
            let body = response.body_mut().with_config().limit(MAX_DOCUMENT_BYTES).read_to_vec()?;
            Ok::<_, ureq::Error>((response.status(), body))
        });
        let (status, body) =
            answer.await.map_err(Error::unavailable)?.map_err(Error::unavailable)?;
        if status.is_server_error() {
            let error = io::Error::other(format!("{address} answered {status}"));
            return Err(Error::unavailable(error).into());
        }
        let document = status.is_success().then(|| serde_json::from_slice(&body).ok()).flatten();
        let document = document.filter(|document: &Document| document.client_id == address);
        document
            .map(|document| document.metadata)
            .ok_or_else(|| invalid("the app does not describe itself at the address in its id"))
    }
}

impl ClientMetadata {
    fn allows(&self, text: &str, redirect: &Url) -> bool {
        if redirect.fragment().is_some() {
            return false;
        }
        if !is_loopback(redirect) {
            return redirect.scheme() == "https"
                && self.redirect_uris.iter().any(|uri| uri == text);
        }
        // An app on a computer uses whichever port is free.
        let without_port = |url: &Url| {
            let mut url = url.clone();
            url.set_port(None).ok().map(|()| url)
        };
        let allowed = self.redirect_uris.iter().filter_map(|uri| Url::parse(uri).ok());
        allowed.into_iter().any(|uri| without_port(&uri) == without_port(redirect))
    }
}

fn invalid(reason: &str) -> ApiError {
    ApiError::InvalidRequest(reason.to_owned())
}

fn is_loopback(url: &Url) -> bool {
    url.scheme() == "http"
        && match url.host() {
            Some(Host::Domain(domain)) => domain == "localhost",
            Some(Host::Ipv4(address)) => address.is_loopback(),
            Some(Host::Ipv6(address)) => address.is_loopback(),
            None => false,
        }
}

/// Keeps strangers from making Tesseract send requests to other machines in its network.
#[derive(Debug, Default)]
struct OnlyPublic(DefaultResolver);

impl Resolver for OnlyPublic {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> std::result::Result<ResolvedSocketAddrs, ureq::Error> {
        let mut public = self.empty();
        for address in self.0.resolve(uri, config, timeout)?.iter() {
            if is_public(address.ip()) {
                public.push(*address);
            }
        }
        if public.is_empty() { Err(ureq::Error::HostNotFound) } else { Ok(public) }
    }
}

/// See the special-purpose address registries of IANA.
fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_public_v4(address),
        IpAddr::V6(address) => is_public_v6(address),
    }
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let [a, b, c, _] = address.octets();
    let is_special = address.is_private()
        || address.is_loopback()
        || address.is_link_local()
        || address.is_documentation()
        || a == 0
        || (a == 100 && (64..128).contains(&b))
        || (a, b, c) == (192, 0, 0)
        || (a == 198 && (b == 18 || b == 19))
        || a >= 224;
    !is_special
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    let [a, b, ..] = address.segments();
    // The second and third contain other addresses, or are for documentation.
    (0x2000..0x4000).contains(&a)
        && !(a == 0x2001 && (b < 0x200 || b == 0xdb8))
        && a != 0x2002
        && !(a == 0x3fff && b < 0x1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_only_the_redirects_of_the_document() {
        let app = ClientMetadata {
            client_name: String::new(),
            redirect_uris: ["https://app.example/back", "http://localhost/back", "app://back"]
                .map(str::to_owned)
                .to_vec(),
        };
        let allows = |uri: &str| app.allows(uri, &Url::parse(uri).unwrap());
        for uri in ["https://app.example/back", "http://localhost:5123/back"] {
            assert!(allows(uri), "{uri}");
        }
        for uri in [
            "https://app.example/back?to=elsewhere",
            "https://app.example:8443/back",
            "https://app.example/back#fragment",
            "http://app.example/back",
            "http://localhost:5123/other",
            "http://127.0.0.1:5123/back",
            "http://localhost.app.example/back",
            "app://back",
        ] {
            assert!(!allows(uri), "{uri}");
        }
    }

    #[test]
    fn registers_only_apps_that_can_get_an_answer() {
        let register = |uri: &str| {
            let redirect_uris = vec![uri.to_owned()];
            register(&ClientMetadata { client_name: "App".to_owned(), redirect_uris })
        };
        let id = register("https://app.example/back").unwrap();
        assert_eq!(registered(&id).unwrap().redirect_uris, ["https://app.example/back"]);
        assert!(register("javascript:alert(1)").is_none());
        assert!(register(&format!("https://app.example/{}", "a".repeat(1_000))).is_none());
    }

    #[test]
    fn finds_apps_only_on_public_websites() {
        let address = |allows_local, id| Clients::new(allows_local).address(id).is_some();
        assert!(address(false, "https://app.example/client.json"));
        assert!(address(true, "http://localhost:5123/client.json"));
        for id in [
            "http://localhost:5123/client.json",
            "http://app.example/client.json",
            "https://app.example/",
            "https://app.example/a/../client.json",
            "https://APP.example/client.json",
            "https://app.example:443/client.json",
            "https://ada@app.example/client.json",
            "https://app.example/client.json#a",
            "some-app",
        ] {
            assert!(!address(false, id), "{id}");
        }

        for ip in ["93.184.215.14", "2606:4700::1111"] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }
        for ip in [
            "0.0.0.0",
            "10.0.0.1",
            "100.64.0.1",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "192.168.1.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:192.168.1.1",
            "64:ff9b::a00:1",
            "2002:c0a8:101::",
            "fd00::1",
            "fe80::1",
            "ff02::1",
        ] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
        let answer = Clients::new(false).http.get("https://localhost/client.json").call();
        assert!(matches!(answer, Err(ureq::Error::HostNotFound)));
    }
}
