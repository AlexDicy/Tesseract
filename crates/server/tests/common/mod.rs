//! Not every test file uses everything in here.
#![allow(dead_code)]

pub mod ai_app;
pub mod device;
pub mod oauth_app;
pub mod provider;

use std::sync::Arc;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::header::{
    ACCEPT, AUTHORIZATION, CONTENT_TYPE, COOKIE, HOST, HeaderName, IF_RANGE, LOCATION, ORIGIN,
    RANGE, SET_COOKIE,
};
use axum::http::{HeaderMap, Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use tempfile::TempDir;
use tesseract_core::{SignInMethod, Tesseract, User};
use tesseract_server::ProviderSettings;
use tesseract_transfer::Transfers;
use tower::ServiceExt;
use url::form_urlencoded;

pub const ADDRESS: &str = "https://tesseract.example";
/// Here, apps on the same computer can connect as well.
pub const LOCAL_ADDRESS: &str = "http://localhost:8080";

/// Talks to the server and keeps cookies, like a browser.
#[derive(Clone)]
pub struct Browser {
    server: Router,
    /// For exports and imports.
    _folder: Arc<TempDir>,
    pub cookies: Vec<(String, String)>,
    pub origin: Option<&'static str>,
    access_token: Option<String>,
}

pub struct Answer {
    pub status: StatusCode,
    pub headers: HeaderMap,
    /// Null if it is not JSON.
    pub body: Value,
    pub bytes: Bytes,
}

impl Browser {
    pub fn new(tesseract: &Tesseract, provider: Option<ProviderSettings>) -> Self {
        Self::at(ADDRESS, tesseract, provider)
    }

    pub fn local(tesseract: &Tesseract) -> Self {
        Self::at(LOCAL_ADDRESS, tesseract, None)
    }

    fn at(
        address: &'static str,
        tesseract: &Tesseract,
        provider: Option<ProviderSettings>,
    ) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let transfers = Transfers::open(tesseract.clone(), folder.path()).unwrap();
        let web_address = address.parse().unwrap();
        let server = tesseract_server::router(tesseract.clone(), transfers, web_address, provider);
        let _folder = Arc::new(folder);
        Self { server, _folder, cookies: Vec::new(), origin: Some(address), access_token: None }
    }

    /// The same server in another browser.
    pub fn other(&self) -> Self {
        Self { cookies: Vec::new(), ..self.clone() }
    }

    pub async fn signed_in_as(&self, tesseract: &Tesseract, user: &User) -> Self {
        let method = SignInMethod::Account {
            issuer: "https://id.example".to_owned(),
            subject: user.name.clone(),
        };
        let sign_in = tesseract.add_sign_in(user, method, "Account", None).await.unwrap();
        let token = tesseract.start_session(user, &sign_in, None).await.unwrap();
        let name = if self.origin == Some(LOCAL_ADDRESS) { "session" } else { "__Host-session" };
        let cookies = vec![(name.to_owned(), token.secret().to_owned())];
        Self { cookies, ..self.clone() }
    }

    pub async fn get(&mut self, path: &str) -> Answer {
        self.send(Method::GET, path, None).await
    }

    /// Only a part of the answer, such as `bytes=100-`, if it still has the given tag.
    pub async fn get_range(&mut self, path: &str, range: &str, tag: &str) -> Answer {
        let headers = [(RANGE, range), (IF_RANGE, tag)];
        self.send_with(&headers, Method::GET, path, Body::empty()).await
    }

    pub async fn post(&mut self, path: &str, body: Value) -> Answer {
        self.send(Method::POST, path, Some(body)).await
    }

    pub async fn put(&mut self, path: &str, body: Value) -> Answer {
        self.send(Method::PUT, path, Some(body)).await
    }

    pub async fn put_bytes(&mut self, path: &str, bytes: &[u8]) -> Answer {
        let body = Body::from(bytes.to_vec());
        self.send_as("application/octet-stream", Method::PUT, path, body).await
    }

    pub async fn delete(&mut self, path: &str) -> Answer {
        self.send(Method::DELETE, path, None).await
    }

    pub async fn post_form(&mut self, path: &str, fields: &[(&str, &str)]) -> Answer {
        let form = form_urlencoded::Serializer::new(String::new()).extend_pairs(fields).finish();
        self.send_as("application/x-www-form-urlencoded", Method::POST, path, form.into()).await
    }

    pub async fn send(&mut self, method: Method, path: &str, body: Option<Value>) -> Answer {
        let body = body.map_or_else(Body::empty, |json| Body::from(json.to_string()));
        self.send_as("application/json", method, path, body).await
    }

    async fn send_as(&mut self, kind: &str, method: Method, path: &str, body: Body) -> Answer {
        self.send_with(&[(CONTENT_TYPE, kind)], method, path, body).await
    }

    async fn send_with(
        &mut self,
        headers: &[(HeaderName, &str)],
        method: Method,
        path: &str,
        body: Body,
    ) -> Answer {
        let mut request =
            Request::builder().method(method).uri(path).header(HOST, "tesseract.example");
        for (name, value) in headers {
            request = request.header(name, *value);
        }
        if let Some(origin) = self.origin {
            request = request.header(ORIGIN, origin);
        }
        if let Some(token) = &self.access_token {
            request = request.header(AUTHORIZATION, format!("Bearer {token}"));
            request = request.header(ACCEPT, "application/json, text/event-stream");
        }
        for (name, value) in &self.cookies {
            request = request.header(COOKIE, format!("{name}={value}"));
        }
        let response = self.server.clone().oneshot(request.body(body).unwrap()).await.unwrap();
        let (head, body) = response.into_parts();
        for cookie in head.headers.get_all(SET_COOKIE) {
            self.keep_cookie(cookie.to_str().unwrap());
        }
        let body = body.collect().await.unwrap().to_bytes();
        let bytes = body.clone();
        let is_json = head.headers.get(CONTENT_TYPE).is_some_and(|kind| kind == "application/json");
        let body = if is_json { serde_json::from_slice(&body).unwrap() } else { Value::Null };
        Answer { status: head.status, headers: head.headers, body, bytes }
    }

    fn keep_cookie(&mut self, cookie: &str) {
        for attribute in ["HttpOnly", "Secure", "SameSite=Lax", "Path=/"] {
            assert!(cookie.contains(attribute), "{cookie}");
        }
        let (name, value) = cookie.split(';').next().unwrap().split_once('=').unwrap();
        self.cookies.retain(|(existing, _)| existing != name);
        if !cookie.contains("Max-Age=0") {
            self.cookies.push((name.to_owned(), value.to_owned()));
        }
    }
}

impl Answer {
    /// The code of an error, or an empty text.
    pub fn code(&self) -> &str {
        self.body["code"].as_str().unwrap_or_default()
    }

    pub fn location(&self) -> &str {
        self.headers[LOCATION].to_str().unwrap()
    }

    /// The body of an answer that must be a success.
    pub fn ok(self) -> Value {
        assert!(self.status.is_success(), "{} {}", self.status, self.body);
        self.body
    }
}
