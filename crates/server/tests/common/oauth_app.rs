use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use url::form_urlencoded;

use super::{Answer, Browser, LOCAL_ADDRESS};

/// From RFC 7636.
const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";

/// An app that asks for access by itself.
pub struct OAuthApp {
    id: String,
}

impl OAuthApp {
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let id = format!("http://{}/client.json", listener.local_addr().unwrap());
        let document = json!({
            "client_id": id,
            "client_name": "Example app",
            "redirect_uris": ["https://app.example/back?from=tesseract"],
        });
        let server = Router::new().route("/client.json", get(async || Json(document)));
        tokio::spawn(async { axum::serve(listener, server).await.unwrap() });
        Self { id }
    }

    /// Without a document of its own.
    pub async fn register(browser: &Browser, redirect_uri: &str) -> Self {
        let mut app = Browser { origin: None, ..browser.other() };
        let metadata = json!({
            "client_name": "Example app",
            "redirect_uris": [redirect_uri],
            "token_endpoint_auth_method": "client_secret_post",
        });
        let registered = app.post("/api/registration", metadata).await.ok();
        assert_eq!(registered["token_endpoint_auth_method"], "none");
        Self { id: registered["client_id"].as_str().unwrap().to_owned() }
    }

    /// What it adds to the address of the page.
    pub fn request(&self, redirect_uri: &str) -> String {
        form_urlencoded::Serializer::new(String::new())
            .extend_pairs([
                ("response_type", "code"),
                ("client_id", &self.id),
                ("redirect_uri", redirect_uri),
                ("code_challenge", CHALLENGE),
                ("code_challenge_method", "S256"),
                ("resource", &format!("{LOCAL_ADDRESS}/mcp")),
                ("state", "a&b"),
                ("scope", "anything"),
            ])
            .finish()
    }

    pub async fn exchange(&self, browser: &Browser, code: &str, verifier: Option<&str>) -> Answer {
        let verifier = verifier.unwrap_or(VERIFIER);
        self.tokens(browser, "authorization_code", &[("code", code), ("code_verifier", verifier)])
            .await
    }

    pub async fn refresh(&self, browser: &Browser, tokens: &Value) -> Answer {
        let token = tokens["refresh_token"].as_str().unwrap();
        self.tokens(browser, "refresh_token", &[("refresh_token", token)]).await
    }

    async fn tokens(&self, browser: &Browser, kind: &str, fields: &[(&str, &str)]) -> Answer {
        let mut app = Browser { origin: None, ..browser.other() };
        let fields = [&[("grant_type", kind), ("client_id", &self.id)], fields].concat();
        app.post_form("/api/token", &fields).await
    }
}
