mod common;

use axum::http::StatusCode;
use common::device::Device;
use common::{Browser, provider};
use serde_json::{Value, json};
use tesseract_core::{Tesseract, User};
use tesseract_testing::{TestDatabase, test_on_each_database};

test_on_each_database!(
    a_passkey_replaces_an_invitation,
    a_provider_account_must_be_linked_first,
    only_the_browser_that_started_can_link_an_account,
    ending_a_session_signs_the_browser_out,
);

async fn invited(tesseract: &Tesseract, name: &str) -> (User, String) {
    let user = tesseract.create_user(name).await.unwrap();
    let (token, _) = tesseract.invite(&user).await.unwrap();
    (user, token.secret().to_owned())
}

async fn a_passkey_replaces_an_invitation(database: &TestDatabase) {
    let tesseract = database.open("model").await;
    let (_, invitation) = invited(&tesseract, "Ada").await;
    let mut browser = Browser::new(&tesseract, None);
    let mut device = Device::new();

    let found = browser.post("/api/invitation", json!({ "token": invitation })).await.ok();
    assert_eq!(found["user_name"], "Ada");
    let invited = json!({ "invitation": invitation });
    let started = browser.post("/api/sign-ins/passkey/options", invited.clone()).await.ok();
    let new = json!({
        "attempt": started["attempt"],
        "credential": device.create(&started["options"]).await,
        "name": "Phone",
    });
    let passkey = browser.post("/api/sign-ins/passkey", new.clone()).await.ok();
    assert_eq!(browser.get("/api/me").await.ok()["name"], "Ada");
    assert_eq!(browser.post("/api/sign-ins/passkey", new).await.code(), "attempt_expired");
    assert_eq!(browser.post("/api/sign-ins/passkey/options", invited).await.code(), "not_found");
    let last = format!("/api/sign-ins/{}", passkey["id"].as_str().unwrap());
    assert_eq!(browser.delete(&last).await.code(), "invalid");

    browser.post("/api/sign-out", Value::Null).await.ok();
    assert_eq!(browser.get("/api/me").await.code(), "not_signed_in");

    let started = browser.post("/api/sign-in/passkey/options", Value::Null).await.ok();
    let proof = json!({
        "attempt": started["attempt"],
        "credential": device.prove(&started["options"]).await,
    });
    let user = browser.post("/api/sign-in/passkey", proof.clone()).await.ok();
    assert_eq!(user["name"], "Ada");
    assert_eq!(browser.get("/api/me").await.ok()["id"], user["id"]);
    assert!(browser.get("/api/sign-ins").await.ok()[0]["last_used_at"].is_string());

    // An intercepted proof is worth nothing, not even for a new attempt.
    let mut thief = browser.other();
    assert_eq!(thief.post("/api/sign-in/passkey", proof.clone()).await.code(), "attempt_expired");
    let started = thief.post("/api/sign-in/passkey/options", Value::Null).await.ok();
    let replayed = json!({ "attempt": started["attempt"], "credential": proof["credential"] });
    assert_eq!(thief.post("/api/sign-in/passkey", replayed).await.code(), "passkey_refused");
}

async fn a_provider_account_must_be_linked_first(database: &TestDatabase) {
    let tesseract = database.open("model").await;
    let (_, invitation) = invited(&tesseract, "Ada").await;
    let mut browser = Browser::new(&tesseract, Some(provider::start().await));
    assert_eq!(browser.get("/api/sign-in").await.ok()["provider"], "Example");

    let page = browser.post("/api/sign-in/provider", Value::Null).await.ok();
    let callback = provider::callback(page["url"].as_str().unwrap(), "ada");
    let refused = browser.get(&callback).await;
    assert_eq!(refused.location(), "/sign-in?error=not_linked");
    assert_eq!(browser.get("/api/me").await.code(), "not_signed_in");

    let invited = json!({ "invitation": invitation });
    let page = browser.post("/api/sign-ins/provider", invited).await.ok();
    let callback = provider::callback(page["url"].as_str().unwrap(), "ada");
    assert_eq!(browser.get(&callback).await.location(), "/");
    assert_eq!(browser.get("/api/sign-ins").await.ok()[0]["name"], "ada@mail.example");

    let mut other = browser.other();
    let page = other.post("/api/sign-in/provider", Value::Null).await.ok();
    let callback = provider::callback(page["url"].as_str().unwrap(), "ada");
    assert_eq!(other.get(&callback).await.location(), "/");
    assert_eq!(other.get("/api/me").await.ok()["name"], "Ada");
}

async fn only_the_browser_that_started_can_link_an_account(database: &TestDatabase) {
    let tesseract = database.open("model").await;
    let (ada, _) = invited(&tesseract, "Ada").await;
    let browser = Browser::new(&tesseract, Some(provider::start().await));
    let mut ada = browser.signed_in_as(&tesseract, &ada).await;

    let page = ada.post("/api/sign-ins/provider", json!({})).await.ok();
    let callback = provider::callback(page["url"].as_str().unwrap(), "ben");
    let elsewhere = browser.other().get(&callback).await;
    assert_eq!(elsewhere.location(), "/sign-in?error=attempt_expired");
    assert_eq!(ada.get(&callback).await.location(), "/settings");
    assert_eq!(ada.get("/api/sign-ins").await.ok().as_array().unwrap().len(), 2);
}

async fn ending_a_session_signs_the_browser_out(database: &TestDatabase) {
    let tesseract = database.open("model").await;
    let (user, invitation) = invited(&tesseract, "Ada").await;
    let mut phone = Browser::new(&tesseract, None).signed_in_as(&tesseract, &user).await;
    let mut laptop = phone.other();
    let mut device = Device::new();
    let started = json!({ "invitation": invitation });
    let started = laptop.post("/api/sign-ins/passkey/options", started).await.ok();
    let credential = device.create(&started["options"]).await;
    let new = json!({ "attempt": started["attempt"], "credential": credential, "name": "Laptop" });
    laptop.post("/api/sign-ins/passkey", new).await.ok();

    let sessions = phone.get("/api/sessions").await.ok();
    let other = sessions.as_array().unwrap().iter().find(|session| session["current"] == false);
    let other = format!("/api/sessions/{}", other.unwrap()["id"].as_str().unwrap());
    phone.delete(&other).await.ok();
    assert_eq!(laptop.get("/api/me").await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(phone.get("/api/me").await.status, StatusCode::OK);
}
