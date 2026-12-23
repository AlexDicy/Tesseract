//! Items with their places and photos.

mod common;

use axum::http::StatusCode;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use common::Browser;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tesseract_core::RecordId;
use tesseract_testing::{LABEL, PHOTO, TestDatabase};

/// A browser that is signed in, and the address of its workspace.
async fn signed_in(database: &TestDatabase) -> (Browser, String) {
    let tesseract = database.open("model").await;
    let user = tesseract.create_user("Ada").await.unwrap();
    let mut browser = Browser::new(&tesseract, None).signed_in_as(&tesseract, &user).await;
    let workspaces = browser.get("/api/workspaces").await.ok();
    let workspace = format!("/api/workspaces/{}", workspaces[0]["id"].as_str().unwrap());
    (browser, workspace)
}

fn new_id() -> String {
    RecordId::generate().to_string()
}

#[tokio::test]
async fn an_item_is_counted_in_its_places() {
    let database = TestDatabase::sqlite();
    let (mut browser, workspace) = signed_in(&database).await;
    let places = format!("{workspace}/places");
    let here = json!({ "latitude": 10.0, "longitude": 20.0 });
    let house = json!({ "id": new_id(), "name": "House", "location": here });
    let house = browser.post(&places, house).await.ok();
    assert_eq!(house["has_location"], true);
    let shelf = json!({ "id": new_id(), "name": "Shelf", "parent_id": house["id"] });
    let shelf = browser.post(&places, shelf).await.ok();

    let stock = json!([{ "count": 3, "place_id": shelf["id"] }, { "count": 1, "place_id": null }]);
    let hammer = json!({ "id": new_id(), "text": "Claw hammer", "stock": stock });
    let hammer = browser.post(&format!("{workspace}/records"), hammer).await.ok();
    assert_eq!(hammer["stock"], stock);
    let id = |place: &Value| place["id"].as_str().unwrap().to_owned();
    let inside = browser.get(&format!("{workspace}/records?place_id={}", id(&house))).await.ok();
    assert_eq!(inside["records"], json!([hammer]));
    let counts = browser.get(&format!("{workspace}/item-counts")).await.ok();
    assert_eq!(counts.as_array().unwrap().len(), 2);
    assert_eq!(counts[0]["items"], 1);
    let found = browser.get(&format!("/api/places/{}", id(&shelf))).await.ok();
    assert_eq!(workspace, format!("/api/workspaces/{}", found["workspace_id"].as_str().unwrap()));
    assert_eq!(found["name"], "Shelf");
    let similar = browser.post("/api/similar-items", json!({ "name": "Hammer" })).await.ok();
    assert_eq!(similar["records"], json!([hammer]));

    let known = browser.post(&format!("{workspace}/place-at-location"), here).await.ok();
    assert_eq!(known["place_id"], house["id"]);
    let house_address = format!("{places}/{}", id(&house));
    assert_eq!(browser.delete(&house_address).await.code(), "place_not_empty");
    let forgotten = browser.delete(&format!("{house_address}/location")).await.ok();
    assert_eq!(forgotten["has_location"], false);
}

#[tokio::test]
async fn a_photo_arrives_in_parts() {
    let database = TestDatabase::sqlite();
    let (mut browser, workspace) = signed_in(&database).await;
    let photos = format!("{workspace}/photos");
    let id = new_id();
    let photo = format!("{photos}/{id}");
    let (first, second) = PHOTO.split_at(20);

    browser.post(&photos, json!({ "id": id })).await.ok();
    browser.put_bytes(&format!("{photo}/content?offset=0"), first).await.ok();
    let continued = browser.post(&photos, json!({ "id": id })).await.ok();
    assert_eq!(continued["received"], 20);
    browser.put_bytes(&format!("{photo}/content?offset=20"), second).await.ok();
    assert_eq!(browser.get(&format!("{photo}?size=small")).await.code(), "not_found");

    let checksum = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(PHOTO));
    let finish = format!("{photo}/finish");
    for _ in 0..2 {
        let finished = browser.post(&finish, json!({ "sha256": checksum })).await.ok();
        assert_eq!(finished["place_id"], Value::Null);
    }
    let shown = browser.get(&format!("{photo}?size=small")).await;
    assert_eq!(shown.status, StatusCode::OK);
    assert_eq!(shown.headers[CONTENT_TYPE], "image/jpeg");
    assert!(shown.headers[CACHE_CONTROL].to_str().unwrap().contains("immutable"));
}

#[tokio::test]
async fn codes_are_listed_until_they_are_removed() {
    let database = TestDatabase::sqlite();
    let (mut browser, workspace) = signed_in(&database).await;
    let photo = new_id();
    let address = format!("{workspace}/photos/{photo}");
    browser.post(&format!("{workspace}/photos"), json!({ "id": photo })).await.ok();
    browser.put_bytes(&format!("{address}/content?offset=0"), LABEL).await.ok();
    let checksum = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(LABEL));
    browser.post(&format!("{address}/finish"), json!({ "sha256": checksum })).await.ok();
    let id = new_id();
    let drill = json!({ "id": id, "text": "Drill", "photo_ids": [photo] });
    browser.post(&format!("{workspace}/records"), drill).await.ok();
    database.open("model").await.read_photos().await.unwrap();

    let address = format!("{workspace}/records/{id}/codes");
    let codes = browser.get(&address).await.ok()["codes"].take();
    assert_eq!(
        (&codes[0]["format"], &codes[0]["text"]),
        (&json!("Code 128"), &json!("SN-4711-AB1234"))
    );
    let code = format!("{address}/{}", codes[0]["id"].as_str().unwrap());
    assert_eq!(browser.delete(&code).await.status, StatusCode::NO_CONTENT);
    assert_eq!(browser.get(&address).await.ok()["codes"], json!([codes[1]]));
}

#[tokio::test]
async fn other_files_are_not_photos() {
    let database = TestDatabase::sqlite();
    let (mut browser, workspace) = signed_in(&database).await;
    let photos = format!("{workspace}/photos");
    let id = new_id();
    browser.post(&photos, json!({ "id": id })).await.ok();
    browser.put_bytes(&format!("{photos}/{id}/content?offset=0"), b"%PDF-1.7").await.ok();
    let checksum = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(b"%PDF-1.7"));
    let finish = format!("{photos}/{id}/finish");
    let finished = browser.post(&finish, json!({ "sha256": checksum })).await;
    assert_eq!(finished.code(), "unsupported_photo");
}
