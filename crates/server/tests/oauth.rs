mod common;

use std::collections::HashMap;

use axum::http::StatusCode;
use axum::http::header::WWW_AUTHENTICATE;
use common::oauth_app::OAuthApp;
use common::{Browser, LOCAL_ADDRESS};
use serde_json::{Value, json};
use tesseract_core::Tesseract;
use tesseract_testing::{TestDatabase, test_on_each_database};
use url::Url;

test_on_each_database!(an_app_gets_access_once_the_person_agrees);

const REDIRECT: &str = "https://app.example/back?from=tesseract";

async fn signed_in(tesseract: &Tesseract) -> (Browser, String) {
    let user = tesseract.create_user("Ada").await.unwrap();
    let mut browser = Browser::local(tesseract).signed_in_as(tesseract, &user).await;
    let workspaces = browser.get("/api/workspaces").await.ok();
    let id = workspaces[0]["id"].as_str().unwrap();
    (browser, format!("/api/workspaces/{id}/authorizations"))
}

/// What the app learns when the person comes back.
fn answer(url: &Value) -> HashMap<String, String> {
    let url = Url::parse(url.as_str().unwrap()).unwrap();
    assert!(url.as_str().starts_with(REDIRECT), "{url}");
    let answer: HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!((answer["state"].as_str(), answer["iss"].as_str()), ("a&b", LOCAL_ADDRESS));
    answer
}

async fn an_app_gets_access_once_the_person_agrees(database: &TestDatabase) {
    let tesseract = database.open("model").await;
    let app = OAuthApp::start().await;
    let (mut browser, authorizations) = signed_in(&tesseract).await;
    let request = app.request(REDIRECT);

    let asking = browser.get(&format!("/api/authorization?{request}")).await.ok();
    assert_eq!(asking["name"], "Example app");
    assert_eq!(asking["website"], "127.0.0.1");
    assert_eq!(asking["redirect_host"], "app.example");
    assert_eq!(answer(&asking["refuse_url"])["error"], "access_denied");

    let allow = format!("{authorizations}?{request}");
    let allowed = browser.post(&allow, json!({ "read_only": true })).await.ok();
    let code = &answer(&allowed["url"])["code"];
    let tokens = app.exchange(&browser, code, None).await.ok();
    assert_eq!(app.exchange(&browser, code, None).await.body["error"], "invalid_grant");

    let mut before = browser.ai_app(tokens["access_token"].as_str().unwrap());
    before.call("search", json!({ "question": "party" })).await.unwrap();
    let refused = before.call("save_note", json!({ "text": "Party on Friday" })).await;
    assert!(refused.unwrap_err().contains("not allowed"));

    let tokens = app.refresh(&browser, &tokens).await.ok();
    let mut after = browser.ai_app(tokens["access_token"].as_str().unwrap());
    after.request("tools/list", json!({})).await.ok();
    let answer = before.request("tools/list", json!({})).await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED);

    let connected = browser.get("/api/access-tokens").await.ok();
    assert_eq!(connected[0]["name"], "Example app");
    assert_eq!(connected[0]["website"], "127.0.0.1");
    let connection = format!("/api/access-tokens/{}", connected[0]["id"].as_str().unwrap());
    browser.delete(&connection).await.ok();
    assert_eq!(app.refresh(&browser, &tokens).await.body["error"], "invalid_grant");
}

#[tokio::test]
async fn a_code_is_worth_nothing_to_someone_else() {
    let database = TestDatabase::sqlite();
    let tesseract = database.open("model").await;
    let app = OAuthApp::start().await;
    let (mut browser, authorizations) = signed_in(&tesseract).await;
    let allow = format!("{authorizations}?{}", app.request(REDIRECT));

    for thief in [(&app, Some("guessed")), (&OAuthApp::start().await, None)] {
        let allowed = browser.post(&allow, json!({ "read_only": false })).await.ok();
        let code = &answer(&allowed["url"])["code"];
        let refused = thief.0.exchange(&browser, code, thief.1).await;
        assert_eq!(refused.status, StatusCode::BAD_REQUEST);
        assert_eq!(refused.body["error"], "invalid_grant");
    }

    let elsewhere = app.request("https://thief.example/back");
    let refused = browser.get(&format!("/api/authorization?{elsewhere}")).await;
    assert_eq!(refused.code(), "invalid");
    let allow = format!("{authorizations}?{elsewhere}");
    let refused = browser.post(&allow, json!({ "read_only": false })).await;
    assert_eq!(refused.code(), "invalid");
}

#[tokio::test]
async fn an_app_can_register_instead_of_describing_itself() {
    let database = TestDatabase::sqlite();
    let tesseract = database.open("model").await;
    let (mut browser, authorizations) = signed_in(&tesseract).await;
    let app = OAuthApp::register(&browser, REDIRECT).await;
    let request = app.request(REDIRECT);
    let asking = browser.get(&format!("/api/authorization?{request}")).await.ok();
    assert_eq!(
        (&asking["name"], &asking["website"]),
        (&json!("Example app"), &json!("app.example"))
    );
    let elsewhere = app.request("https://thief.example/back");
    let refused = browser.get(&format!("/api/authorization?{elsewhere}")).await;
    assert_eq!(refused.code(), "invalid");

    let allow = format!("{authorizations}?{request}");
    let allowed = browser.post(&allow, json!({ "read_only": true })).await.ok();
    let tokens = app.exchange(&browser, &answer(&allowed["url"])["code"], None).await.ok();
    let tokens = app.refresh(&browser, &tokens).await.ok();
    let mut app = browser.ai_app(tokens["access_token"].as_str().unwrap());
    app.call("search", json!({ "question": "party" })).await.unwrap();
}

#[tokio::test]
async fn an_app_without_a_token_learns_how_to_get_one() {
    let database = TestDatabase::sqlite();
    let mut browser = Browser::local(&database.open("model").await);
    let refused = browser.ai_app("unknown").request("tools/list", json!({})).await;
    let resource = "/.well-known/oauth-protected-resource/mcp";
    assert_eq!(
        refused.headers[WWW_AUTHENTICATE],
        format!("Bearer resource_metadata=\"{LOCAL_ADDRESS}{resource}\""),
    );

    let resource = browser.get(resource).await.ok();
    assert_eq!(resource["resource"], format!("{LOCAL_ADDRESS}/mcp"));
    assert_eq!(resource["authorization_servers"], json!([LOCAL_ADDRESS]));
    let server = browser.get("/.well-known/oauth-authorization-server").await.ok();
    assert_eq!(server["issuer"], LOCAL_ADDRESS);
    assert_eq!(server["authorization_endpoint"], format!("{LOCAL_ADDRESS}/authorize"));
    assert_eq!(server["token_endpoint"], format!("{LOCAL_ADDRESS}/api/token"));
}
