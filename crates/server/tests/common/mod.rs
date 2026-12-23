//! Not every test file uses everything in here.
#![allow(dead_code)]

pub mod ai_app;
pub mod device;
pub mod provider;

use axum::Router;
use axum::body::Body;
use axum::http::header::{
    ACCEPT, AUTHORIZATION, CONTENT_TYPE, COOKIE, HOST, LOCATION, ORIGIN, SET_COOKIE,
};
use axum::http::{HeaderMap, Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use tesseract_core::{SignInMethod, Tesseract, User};
use tesseract_server::ProviderSettings;
use tower::ServiceExt;

pub const ADDRESS: &str = "https://tesseract.example";

/// Talks to the server and keeps cookies, like a browser.
#[derive(Clone)]
pub struct Browser {
    server: Router,
    pub cookies: Vec<(String, String)>,
    pub origin: Option<&'static str>,
    access_token: Option<String>,
}

pub struct Answer {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Value,
}

impl Browser {
    pub fn new(tesseract: &Tesseract, provider: Option<ProviderSettings>) -> Self {
        let address = ADDRESS.parse().unwrap();
        let server = tesseract_server::router(tesseract.clone(), address, provider);
        Self { server, cookies: Vec::new(), origin: Some(ADDRESS), access_token: None }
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
        let cookies = vec![("__Host-session".to_owned(), token.secret().to_owned())];
        Self { cookies, ..self.clone() }
    }

    pub async fn get(&mut self, path: &str) -> Answer {
        self.send(Method::GET, path, None).await
    }

    pub async fn post(&mut self, path: &str, body: Value) -> Answer {
        self.send(Method::POST, path, Some(body)).await
    }

    pub async fn put(&mut self, path: &str, body: Value) -> Answer {
        self.send(Method::PUT, path, Some(body)).await
    }

    pub async fn delete(&mut self, path: &str) -> Answer {
        self.send(Method::DELETE, path, None).await
    }

    pub async fn send(&mut self, method: Method, path: &str, body: Option<Value>) -> Answer {
        let mut request =
            Request::builder().method(method).uri(path).header(HOST, "tesseract.example");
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
        let body = match body {
            Some(json) => {
                request = request.header(CONTENT_TYPE, "application/json");
                Body::from(json.to_string())
            }
            None => Body::empty(),
        };

        let response = self.server.clone().oneshot(request.body(body).unwrap()).await.unwrap();
        let (head, body) = response.into_parts();
        for cookie in head.headers.get_all(SET_COOKIE) {
            self.keep_cookie(cookie.to_str().unwrap());
        }
        let body = body.collect().await.unwrap().to_bytes();
        let body =
            if body.is_empty() { Value::Null } else { serde_json::from_slice(&body).unwrap() };
        Answer { status: head.status, headers: head.headers, body }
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
