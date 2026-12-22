use std::str::FromStr;

use url::{Host, Url};

/// Where people open Tesseract, such as `https://tesseract.example`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebAddress {
    url: Url,
    origin: String,
    domain: String,
}

#[derive(Debug, thiserror::Error)]
#[error("must look like https://tesseract.example, or http://localhost:8080 to try it")]
pub struct InvalidWebAddress;

impl WebAddress {
    pub fn origin(&self) -> &str {
        &self.origin
    }

    pub(crate) fn url(&self) -> &Url {
        &self.url
    }

    /// Passkeys only work on this domain.
    pub(crate) fn domain(&self) -> &str {
        &self.domain
    }

    pub(crate) fn is_https(&self) -> bool {
        self.url.scheme() == "https"
    }

    /// The token is in the part of the link that browsers do not send, to keep it out of logs.
    pub fn invitation_link(&self, token: &tesseract_core::Token) -> String {
        format!("{}/welcome#{}", self.origin, token.secret())
    }
}

impl FromStr for WebAddress {
    type Err = InvalidWebAddress;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let url = Url::parse(text).map_err(|_| InvalidWebAddress)?;
        let Some(Host::Domain(domain)) = url.host() else { return Err(InvalidWebAddress) };
        let secure = url.scheme() == "https" || (url.scheme() == "http" && domain == "localhost");
        let only_origin = url.path() == "/" && url.query().is_none() && url.fragment().is_none();
        let no_account = url.username().is_empty() && url.password().is_none();
        if !(secure && only_origin && no_account) {
            return Err(InvalidWebAddress);
        }
        let (origin, domain) = (url.origin().ascii_serialization(), domain.to_owned());
        Ok(Self { url, origin, domain })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_what_sign_in_works_with() {
        let origin = |text: &str| text.parse::<WebAddress>().ok().map(|address| address.origin);
        assert_eq!(origin("https://Notes.example:443/").as_deref(), Some("https://notes.example"));
        assert_eq!(origin("http://localhost:8080").as_deref(), Some("http://localhost:8080"));
        for refused in ["http://notes.example", "https://192.168.1.2", "https://a.example/notes"] {
            assert_eq!(origin(refused), None, "{refused}");
        }
    }
}
