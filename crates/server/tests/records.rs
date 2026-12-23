mod common;

use axum::http::StatusCode;
use common::Browser;
use serde_json::{Value, json};
use tesseract_core::RecordId;
use tesseract_testing::TestDatabase;

/// A browser that is signed in, and the address of its workspace.
async fn signed_in(database: &TestDatabase) -> (Browser, String) {
    let tesseract = database.open("model").await;
    let user = tesseract.create_user("Ada").await.unwrap();
    let mut browser = Browser::new(&tesseract, None).signed_in_as(&tesseract, &user).await;
    let workspaces = browser.get("/api/workspaces").await.ok();
    let workspace = format!("/api/workspaces/{}", workspaces[0]["id"].as_str().unwrap());
    (browser, workspace)
}

fn note(text: &str) -> Value {
    json!({ "id": RecordId::generate().to_string(), "text": text })
}

fn texts(page: &Value) -> Vec<&str> {
    let records = page["records"].as_array().unwrap();
    records.iter().map(|record| record["text"].as_str().unwrap()).collect()
}

#[tokio::test]
async fn a_note_can_be_saved_found_changed_deleted_and_restored() {
    let database = TestDatabase::sqlite();
    let (mut browser, workspace) = signed_in(&database).await;
    let records = format!("{workspace}/records");

    let new = note("The ladder is in the garage");
    let saved = browser.post(&records, new.clone()).await.ok();
    assert_eq!(browser.post(&records, new).await.ok(), saved);
    let bins = browser.post(&records, note("Bins go out on Monday")).await.ok();

    let record = format!("{records}/{}", saved["id"].as_str().unwrap());
    let change = json!({ "text": "The ladder is in the attic", "context": "For high shelves" });
    let changed = browser.put(&record, change).await.ok();
    assert_eq!(changed["created_at"], saved["created_at"]);
    let question = json!({ "question": "Where is the ladder?", "limit": 1 });
    let found = browser.post(&format!("{workspace}/search"), question).await.ok();
    assert_eq!(found["records"], json!([changed]));

    assert_eq!(browser.delete(&record).await.status, StatusCode::NO_CONTENT);
    assert_eq!(browser.get(&record).await.code(), "not_found");

    browser.delete(&format!("{records}/{}", bins["id"].as_str().unwrap())).await;
    let first = browser.get("/api/trash?limit=1").await.ok();
    assert_eq!(texts(&first), ["Bins go out on Monday"]);
    let next = first["next"].as_str().unwrap();
    let second = browser.get(&format!("/api/trash?after={next}")).await.ok();
    assert_eq!(texts(&second), ["The ladder is in the attic"]);
    assert!(
        second["records"][0]["expires_at"].as_str() > second["records"][0]["deleted_at"].as_str()
    );

    let trashed = |record: &Value| format!("{workspace}/trash/{}", record["id"].as_str().unwrap());
    let restored = browser.post(&format!("{}/restore", trashed(&saved)), json!({})).await.ok();
    assert_eq!(restored, changed);
    assert_eq!(browser.get(&record).await.ok(), changed);
    assert_eq!(browser.delete(&trashed(&bins)).await.status, StatusCode::NO_CONTENT);
    assert_eq!(texts(&browser.get("/api/trash").await.ok()), [""; 0]);
}

#[tokio::test]
async fn an_existing_note_can_be_updated_and_returned_to_an_earlier_version() {
    let database = TestDatabase::sqlite();
    let (mut browser, workspace) = signed_in(&database).await;
    let records = format!("{workspace}/records");
    let saved = browser.post(&records, note("The ladder is in the garage")).await.ok();

    let new = json!({ "text": "Lent the ladder to Tom" });
    let similar = browser.post("/api/similar-notes", new.clone()).await.ok();
    assert_eq!(similar["records"], json!([saved]));
    let record = format!("{records}/{}", saved["id"].as_str().unwrap());
    browser.put(&record, new).await.ok();

    let versions = browser.get(&format!("{record}/versions")).await.ok();
    let earlier = json!({
        "id": versions[0]["id"],
        "text": saved["text"],
        "context": null,
        "stock": [],
        "saved_at": saved["updated_at"],
    });
    assert_eq!(versions, json!([earlier]));
    let restore = format!("{record}/versions/{}/restore", versions[0]["id"].as_str().unwrap());
    assert_eq!(browser.post(&restore, json!({})).await.ok()["text"], saved["text"]);
}

#[tokio::test]
async fn a_note_is_found_from_every_workspace_and_can_move() {
    let database = TestDatabase::sqlite();
    let (mut browser, personal) = signed_in(&database).await;
    let family = json!({ "id": RecordId::generate().to_string(), "name": "Family" });
    let family = browser.post("/api/workspaces", family).await.ok();
    let saved = browser.post(&format!("{personal}/records"), note("Alarm code")).await.ok();

    let id = saved["id"].as_str().unwrap();
    let to_family = json!({ "workspace_id": family["id"] });
    let moved = browser.post(&format!("{personal}/records/{id}/move"), to_family).await.ok();
    assert_eq!(moved["workspace_id"], family["id"]);
    let question = json!({ "question": "alarm" });
    let found = browser.post("/api/search", question.clone()).await.ok();
    assert_eq!(found["records"], json!([moved]));
    let found = browser.post(&format!("{personal}/search"), question).await.ok();
    assert_eq!(found["records"], json!([]));
}

#[tokio::test]
async fn a_copy_learns_what_changed() {
    let database = TestDatabase::sqlite();
    let (mut browser, workspace) = signed_in(&database).await;
    let records = format!("{workspace}/records");
    let ladder = browser.post(&records, note("The ladder is in the garage")).await.ok();
    let bins = browser.post(&records, note("Bins go out on Monday")).await.ok();

    let record = |note: &Value| format!("{records}/{}", note["id"].as_str().unwrap());
    let change = json!({ "text": "The ladder is in the attic" });
    let changed = browser.put(&record(&ladder), change).await.ok();
    browser.delete(&record(&bins)).await;
    let change = json!({
        "id": changed["id"],
        "workspace_id": changed["workspace_id"],
        "updated_at": changed["updated_at"],
    });
    assert_eq!(browser.get("/api/records").await.ok(), json!([change]));

    let ids = json!({ "ids": [ladder["id"], bins["id"]] });
    assert_eq!(browser.post("/api/records", ids).await.ok()["records"], json!([changed]));
    let too_many = json!({ "ids": vec![&ladder["id"]; 101] });
    assert_eq!(browser.post("/api/records", too_many).await.code(), "invalid");
}

#[tokio::test]
async fn pages_follow_each_other() {
    let database = TestDatabase::sqlite();
    let (mut browser, workspace) = signed_in(&database).await;
    let records = format!("{workspace}/records");
    for text in ["one", "two", "three"] {
        browser.post(&records, note(text)).await.ok();
    }

    let first = browser.get(&format!("{records}?limit=2")).await.ok();
    assert_eq!(texts(&first), ["three", "two"]);
    let next = first["next"].as_str().unwrap();
    let second = browser.get(&format!("{records}?limit=2&after={next}")).await.ok();
    assert_eq!(texts(&second), ["one"]);
    assert_eq!(second["next"], Value::Null);
}

#[tokio::test]
async fn refused_requests_say_why() {
    let database = TestDatabase::sqlite();
    let (mut browser, workspace) = signed_in(&database).await;
    let records = format!("{workspace}/records");

    let key = ["-----BEGIN ", "PRIVATE KEY-----"].concat();
    assert_eq!(browser.post(&records, note(&key)).await.code(), "contains_secret");
    assert_eq!(browser.post(&records, json!({ "text": "No id" })).await.code(), "invalid");
    assert_eq!(browser.get(&format!("{records}?after=x")).await.code(), "invalid");
    assert_eq!(browser.get("/api/workspaces/x/records").await.code(), "not_found");
    assert_eq!(browser.get("/api/nothing").await.code(), "not_found");

    browser.origin = Some("https://other.example");
    assert_eq!(browser.post(&records, note("Hello")).await.code(), "not_allowed");
    assert_eq!(texts(&browser.get(&records).await.ok()), [""; 0]);
}
