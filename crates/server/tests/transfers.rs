//! Exports and imports.

mod common;

use std::time::Duration;

use axum::http::StatusCode;
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, ETAG};
use common::Browser;
use serde_json::{Value, json};
use tesseract_core::RecordId;
use tesseract_testing::TestDatabase;
use tokio::time::sleep;

fn new_id() -> String {
    RecordId::generate().to_string()
}

async fn wait(browser: &mut Browser, path: &str) -> Value {
    loop {
        let transfer = browser.get(path).await.ok();
        if !["preparing", "checking", "importing"].contains(&transfer["status"].as_str().unwrap()) {
            return transfer;
        }
        sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test]
async fn an_interrupted_download_and_upload_continue() {
    let database = TestDatabase::sqlite();
    let tesseract = database.open("model").await;
    let ada = tesseract.create_user("Ada").await.unwrap();
    let ben = tesseract.create_user("Ben").await.unwrap();
    let browser = Browser::new(&tesseract, None);
    let mut ada = browser.signed_in_as(&tesseract, &ada).await;
    let mut ben = browser.signed_in_as(&tesseract, &ben).await;
    let workspace = ada.get("/api/workspaces").await.ok()[0]["id"].clone();
    let records = format!("/api/workspaces/{}/records", workspace.as_str().unwrap());
    let note = json!({ "id": new_id(), "text": "The ladder is in the garage" });
    ada.post(&records, note.clone()).await.ok();

    assert_eq!(ada.get("/api/export").await.ok(), Value::Null);
    let new = json!({ "id": new_id(), "workspace_ids": [workspace] });
    for _ in 0..2 {
        ada.post("/api/export", new.clone()).await.ok();
    }
    let export = wait(&mut ada, "/api/export").await;
    assert_eq!((&export["status"], &export["records"]), (&json!("ready"), &json!(1)));

    let path = format!("/api/export/{}/file", export["id"].as_str().unwrap());
    let whole = ada.get(&path).await;
    assert_eq!(whole.status, StatusCode::OK);
    let file = whole.bytes;
    let size = file.len();
    assert_eq!((&export["size"], &whole.headers[CONTENT_LENGTH]), (&json!(size), &size.into()));
    let disposition = whole.headers[CONTENT_DISPOSITION].to_str().unwrap();
    assert_eq!(disposition, format!("attachment; filename={}", export["file_name"]));
    let tag = whole.headers[ETAG].to_str().unwrap();
    let rest = ada.get_range(&path, "bytes=100-", tag).await;
    assert_eq!((rest.status, &rest.bytes[..]), (StatusCode::PARTIAL_CONTENT, &file[100..]));
    let range = format!("bytes 100-{}/{size}", size - 1);
    assert_eq!(rest.headers[CONTENT_RANGE].to_str().unwrap(), range);
    let changed = ada.get_range(&path, "bytes=100-", "\"other\"").await;
    assert_eq!((changed.status, changed.bytes), (StatusCode::OK, file.clone()));
    let too_far = ada.get_range(&path, &format!("bytes={size}-"), tag).await;
    assert_eq!(too_far.status, StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(ben.get(&path).await.code(), "not_found");

    let id = new_id();
    let new = json!({ "id": id, "file_name": "export.zip", "size": size });
    ben.post("/api/import", new.clone()).await.ok();
    let import = format!("/api/import/{id}");
    let (first, second) = file.split_at(100);
    ben.put_bytes(&format!("{import}/content?offset=0"), first).await.ok();
    assert_eq!(
        ada.put_bytes(&format!("{import}/content?offset=100"), b"x").await.code(),
        "not_found"
    );
    let continued = ben.post("/api/import", new).await.ok();
    assert_eq!((&continued["received"], &continued["status"]), (&json!(100), &json!("uploading")));
    ben.put_bytes(&format!("{import}/content?offset=100"), second).await.ok();
    let ready = wait(&mut ben, "/api/import").await;
    let expected = json!({ "id": workspace, "name": "Personal", "records": 1, "photos": 0 });
    assert_eq!(ready["contents"]["workspaces"], json!([expected]));

    let into = |to: &Value| json!({ "workspaces": [{ "from_id": workspace, "to_id": to }] });
    let start = format!("{import}/start");
    assert_eq!(ben.post(&start, into(&workspace)).await.code(), "not_found");
    let own = ben.get("/api/workspaces").await.ok()[0]["id"].clone();
    ben.post(&start, into(&own)).await.ok();
    let done = wait(&mut ben, "/api/import").await;
    assert_eq!((&done["status"], &done["progress"]["added"]), (&json!("done"), &json!(1)));
    let found = ben.post("/api/search", json!({ "question": "ladder" })).await.ok();
    assert_eq!(found["records"][0]["text"], note["text"]);
    ben.delete(&import).await.ok();
    assert_eq!(ben.get("/api/import").await.ok(), Value::Null);
}
