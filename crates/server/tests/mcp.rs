mod common;

use axum::http::StatusCode;
use common::Browser;
use common::ai_app::AiApp;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tesseract_core::{AccessTokenId, Checksum, PhotoId, RecordId, Tesseract, User};
use tesseract_testing::{PHOTO, TestDatabase, test_on_each_database};

test_on_each_database!(an_app_sees_only_the_workspace_of_its_token);

/// A browser that is signed in, and the address of its workspace.
async fn signed_in(tesseract: &Tesseract, user: &User) -> (Browser, String) {
    let mut browser = Browser::new(tesseract, None).signed_in_as(tesseract, user).await;
    let workspaces = browser.get("/api/workspaces").await.ok();
    let workspace = format!("/api/workspaces/{}", workspaces[0]["id"].as_str().unwrap());
    (browser, workspace)
}

async fn connect(browser: &mut Browser, workspace: &str, read_only: bool) -> AiApp {
    let id = AccessTokenId::generate().to_string();
    let new = json!({
        "id": id,
        "name": "App",
        "read_only": read_only,
        "can_change_texts": true,
        "can_see_photos": true,
        "can_delete_and_restore": true,
        "can_move": true,
    });
    let created = browser.post(&format!("{workspace}/access-tokens"), new).await.ok();
    browser.ai_app(created["secret"].as_str().unwrap())
}

const NOT_ALLOWED: &str = "the person has not allowed this app to do that. They can change it \
    under \"AI apps\" in Tesseract's settings";

fn texts(records: &Value) -> Vec<&str> {
    records.as_array().unwrap().iter().map(|record| record["text"].as_str().unwrap()).collect()
}

async fn an_app_sees_only_the_workspace_of_its_token(database: &TestDatabase) {
    let tesseract = database.open("model").await;
    let ada = tesseract.create_user("Ada").await.unwrap();
    let ben = tesseract.create_user("Ben").await.unwrap();
    let (mut ada, adas_workspace) = signed_in(&tesseract, &ada).await;
    let (mut ben, bens_workspace) = signed_in(&tesseract, &ben).await;
    let mut adas_app = connect(&mut ada, &adas_workspace, false).await;
    let mut bens_app = connect(&mut ben, &bens_workspace, true).await;

    adas_app.call("save_note", json!({ "text": "Party on Friday" })).await.unwrap();
    let question = json!({ "question": "When is the party?" });
    let found = adas_app.call("search", question.clone()).await.unwrap();
    assert_eq!(texts(&found["notes"]), ["Party on Friday"]);
    let found_party = found["notes"][0].clone();
    let found = bens_app.call("search", question).await.unwrap();
    assert_eq!(found["notes"], json!([]));

    let party = json!({ "id": found_party["id"], "text": "No party" });
    assert_eq!(bens_app.call("update_text", party).await.unwrap_err(), NOT_ALLOWED);
    let refused = bens_app.call("save_note", json!({ "text": "No party" })).await;
    assert_eq!(refused.unwrap_err(), NOT_ALLOWED);

    let mut bens_other_app = connect(&mut ben, &bens_workspace, false).await;
    let id = &found_party["id"];
    let one = json!({ "id": id });
    adas_app.call("update_text", json!({ "id": id, "text": "Party on Monday" })).await.unwrap();
    let versions = adas_app.call("list_versions", one.clone()).await.unwrap();
    let version = &versions["versions"][0]["version_id"];
    for (tool, arguments) in [
        ("update_text", json!({ "id": id, "text": "No party" })),
        ("view_photo", one.clone()),
        ("delete", one.clone()),
        ("list_versions", one.clone()),
        ("restore_version", json!({ "id": id, "version_id": version })),
        ("move_to_workspace", json!({ "id": id, "workspace": "Personal" })),
    ] {
        let refused = bens_other_app.call(tool, arguments).await;
        assert_eq!(refused.unwrap_err(), "record not found", "{tool}");
    }
    adas_app.call("delete", one.clone()).await.unwrap();
    let deleted = bens_other_app.call("list_deleted", json!({})).await.unwrap();
    assert_eq!(deleted["notes"], json!([]));
    let refused = bens_other_app.call("restore_deleted", one.clone()).await;
    assert_eq!(refused.unwrap_err(), "record not found");
    assert_eq!(bens_app.call("list_deleted", json!({})).await.unwrap_err(), NOT_ALLOWED);
    let restored = adas_app.call("restore_deleted", one).await.unwrap();
    assert_eq!(restored["text"], "Party on Monday");
}

#[tokio::test]
async fn a_repeated_save_adds_nothing_until_the_note_is_edited() {
    let database = TestDatabase::sqlite();
    let tesseract = database.open("model").await;
    let user = tesseract.create_user("Ada").await.unwrap();
    let (mut browser, workspace) = signed_in(&tesseract, &user).await;
    let mut app = connect(&mut browser, &workspace, false).await;
    let records = format!("{workspace}/records");

    let ladder = json!({ "text": "The ladder is in the garage" });
    let saved = app.call("save_note", ladder.clone()).await.unwrap();
    assert_eq!(saved["is_saved"], true);
    assert_eq!(app.call("save_note", ladder.clone()).await.unwrap(), saved);
    let listed = browser.get(&records).await.ok();
    assert_eq!(texts(&listed["records"]), ["The ladder is in the garage"]);

    let record = format!("{records}/{}", listed["records"][0]["id"].as_str().unwrap());
    browser.put(&record, json!({ "text": "The ladder is in the attic" })).await.ok();
    let similar = app.call("save_note", ladder.clone()).await.unwrap();
    assert_eq!(similar["is_saved"], false);
    assert_eq!(texts(&similar["similar_notes"]), ["The ladder is in the attic"]);

    let mut anyway = ladder;
    anyway["even_if_similar"] = true.into();
    for _ in 0..2 {
        assert_eq!(app.call("save_note", anyway.clone()).await.unwrap()["is_saved"], true);
        let listed = browser.get(&records).await.ok();
        assert_eq!(listed["records"].as_array().unwrap().len(), 2);
    }
}

#[tokio::test]
async fn an_app_changes_texts_and_sees_photos_if_the_person_allows_it() {
    let database = TestDatabase::sqlite();
    let tesseract = database.open("model").await;
    let user = tesseract.create_user("Ada").await.unwrap();
    let (mut browser, workspace) = signed_in(&tesseract, &user).await;
    let access = tesseract.open_workspaces(&user).await.unwrap().remove(0);
    let photo = PhotoId::generate();
    tesseract.start_photo(&access, photo).await.unwrap();
    tesseract.receive_photo(&access, photo, 0, PHOTO.to_vec()).await.unwrap();
    let checksum = Checksum(Sha256::digest(PHOTO).into());
    tesseract.finish_photo(&access, photo, checksum).await.unwrap();
    let drill = json!({
        "id": RecordId::generate().to_string(),
        "text": "Drill, 12 V",
        "context": "Makes holes",
        "stock": [{ "count": 1 }],
        "photo_ids": [photo.to_string()],
    });
    let drill = browser.post(&format!("{workspace}/records"), drill).await.ok();

    // As connections are that existed before apps could do this.
    let new =
        json!({ "id": AccessTokenId::generate().to_string(), "name": "App", "read_only": false });
    let created = browser.post(&format!("{workspace}/access-tokens"), new.clone()).await.ok();
    let mut app = browser.ai_app(created["secret"].as_str().unwrap());
    let correction = json!({ "id": drill["id"], "text": "Drill, 18 V" });
    let photo = json!({ "id": drill["id"] });
    let refused = app.call("update_text", correction.clone()).await;
    assert_eq!(refused.unwrap_err(), NOT_ALLOWED);
    assert_eq!(app.call("view_photo", photo.clone()).await.unwrap_err(), NOT_ALLOWED);

    let rights = json!({ "read_only": false, "can_change_texts": true, "can_see_photos": true });
    let token = format!("/api/access-tokens/{}", new["id"].as_str().unwrap());
    let changed = browser.put(&format!("{token}/rights"), rights).await;
    assert_eq!(changed.status, StatusCode::NO_CONTENT);
    let changed = app.call("update_text", correction).await.unwrap();
    assert_eq!(changed["before"]["text"], "Drill, 12 V");
    let now = &changed["now"];
    assert_eq!((&now["text"], &now["context"]), (&json!("Drill, 18 V"), &json!("Makes holes")));
    assert_eq!((&now["stock"][0]["count"], &now["photos"]), (&json!(1), &json!(1)));

    let params = json!({ "name": "view_photo", "arguments": photo });
    let shown = app.request("tools/call", params).await.ok();
    let image = &shown["result"]["content"][1];
    assert_eq!((&image["type"], &image["mimeType"]), (&json!("image"), &json!("image/jpeg")));
    let missing = json!({ "id": drill["id"], "number": 2 });
    let missing = app.call("view_photo", missing).await.unwrap_err();
    assert_eq!(missing, "there is no photo 2, only 1 in total");
}

#[tokio::test]
async fn an_app_deletes_and_goes_back_if_the_person_allows_it() {
    let database = TestDatabase::sqlite();
    let tesseract = database.open("model").await;
    let user = tesseract.create_user("Ada").await.unwrap();
    let (mut browser, workspace) = signed_in(&tesseract, &user).await;
    let mut app = connect(&mut browser, &workspace, false).await;

    let shelf = json!([{ "count": 3, "place": ["House", "Shelf"] }]);
    let hammer = json!({ "name": "Claw hammer", "stock": shelf });
    let hammer = app.call("save_item", hammer).await.unwrap();
    let id = &hammer["id"];
    let one = json!({ "id": id });
    app.call("update_text", json!({ "id": id, "text": "Hammer" })).await.unwrap();
    app.call("update_stock", json!({ "item_id": id, "stock": [{ "count": 1, "place": [] }] }))
        .await
        .unwrap();
    let listed = app.call("list_versions", one.clone()).await.unwrap();
    assert_eq!(listed["now"]["stock"], json!([{ "count": 1, "place": [] }]));
    assert_eq!(texts(&listed["versions"]), ["Hammer", "Claw hammer"]);
    let first = json!({ "id": id, "version_id": listed["versions"][1]["version_id"] });
    let restored = app.call("restore_version", first).await.unwrap();
    assert_eq!((&restored["text"], &restored["stock"]), (&json!("Claw hammer"), &shelf));

    let bins = app.call("save_note", json!({ "text": "Bins go out" })).await.unwrap();
    for id in [&bins["note"]["id"], id] {
        app.call("delete", json!({ "id": id })).await.unwrap();
    }
    let found = app.call("search", json!({ "question": "hammer" })).await.unwrap();
    assert_eq!(found["notes"], json!([]));
    let deleted = app.call("list_deleted", json!({})).await.unwrap();
    assert_eq!(texts(&deleted["notes"]), ["Claw hammer", "Bins go out"]);
    let next = json!({ "deleted_before": deleted["notes"][0]["deleted_at"] });
    let next = app.call("list_deleted", next).await.unwrap();
    assert_eq!(texts(&next["notes"]), ["Bins go out"]);
    for _ in 0..2 {
        assert_eq!(app.call("restore_deleted", one.clone()).await.unwrap(), restored);
    }

    let token = browser.get("/api/access-tokens").await.ok()[0]["id"].clone();
    let rights = json!({ "read_only": false, "can_change_texts": true, "can_see_photos": true });
    let token = format!("/api/access-tokens/{}/rights", token.as_str().unwrap());
    browser.put(&token, rights).await;
    for tool in ["delete", "restore_deleted", "list_versions"] {
        assert_eq!(app.call(tool, one.clone()).await.unwrap_err(), NOT_ALLOWED, "{tool}");
    }
    let family = json!({ "id": id, "workspace": "Personal" });
    assert_eq!(app.call("move_to_workspace", family).await.unwrap_err(), NOT_ALLOWED);
}

#[tokio::test]
async fn the_tools_are_described_in_a_way_that_every_model_accepts() {
    let database = TestDatabase::sqlite();
    let tesseract = database.open("model").await;
    let user = tesseract.create_user("Ada").await.unwrap();
    let (mut browser, workspace) = signed_in(&tesseract, &user).await;
    let mut app = connect(&mut browser, &workspace, true).await;
    let tools = app.request("tools/list", json!({})).await.ok();
    for tool in tools["result"]["tools"].as_array().unwrap() {
        let schema = tool["inputSchema"].to_string();
        for unsupported in ["$ref", "null", "anyOf", "\"format\""] {
            assert!(!schema.contains(unsupported), "{schema}");
        }
    }
}

#[tokio::test]
async fn items_are_saved_and_moved_by_the_names_of_places() {
    let database = TestDatabase::sqlite();
    let tesseract = database.open("model").await;
    let user = tesseract.create_user("Ada").await.unwrap();
    let (mut browser, workspace) = signed_in(&tesseract, &user).await;
    let mut app = connect(&mut browser, &workspace, false).await;

    let shelf = json!([{ "count": 3, "place": ["House", "Cellar", "Shelf"] }]);
    let hammer = json!({ "name": "Claw hammer", "context": "Drives nails", "stock": shelf });
    let saved = app.call("save_item", hammer.clone()).await.unwrap();
    assert_eq!(app.call("save_item", hammer).await.unwrap(), saved);
    assert_eq!(saved["stock"], shelf);
    let places = app.call("list_places", json!({})).await.unwrap();
    let expected = json!([["House"], ["House", "Cellar"], ["House", "Cellar", "Shelf"]]);
    let expected = json!([{ "workspace": "Personal", "places": expected }]);
    assert_eq!(places["workspaces"], expected);

    let split = json!([{ "count": 2, "place": ["house", "cellar"] }, { "count": 1, "place": [] }]);
    let update = json!({ "item_id": saved["id"], "stock": split });
    app.call("update_stock", update).await.unwrap();
    let found = app.call("search", json!({ "question": "hammer" })).await.unwrap();
    let split = json!([{ "count": 2, "place": ["House", "Cellar"] }, { "count": 1, "place": [] }]);
    assert_eq!(found["notes"][0]["stock"], split);
    assert_eq!(found["notes"].as_array().unwrap().len(), 1);

    let note = app.call("save_note", json!({ "text": "Bins go out" })).await.unwrap();
    let similar = app.call("similar_items", json!({ "name": "Hammer" })).await.unwrap();
    assert_eq!(similar["notes"], found["notes"]);
    let update = json!({ "item_id": note["note"]["id"], "stock": shelf });
    assert!(app.call("update_stock", update).await.is_err());
}

#[tokio::test]
async fn an_app_saves_in_the_main_workspace_unless_it_names_another() {
    let database = TestDatabase::sqlite();
    let tesseract = database.open("model").await;
    let user = tesseract.create_user("Ada").await.unwrap();
    let (mut browser, personal) = signed_in(&tesseract, &user).await;
    let mut others = Vec::new();
    for name in ["Family", "personal"] {
        let new = json!({ "id": AccessTokenId::generate().to_string(), "name": name });
        others.push(browser.post("/api/workspaces", new).await.ok()["id"].clone());
    }
    let new = json!({
        "id": AccessTokenId::generate().to_string(),
        "name": "App",
        "read_only": false,
        "can_move": true,
        "other_workspace_ids": others,
    });
    let created = browser.post(&format!("{personal}/access-tokens"), new).await.ok();
    let mut app = browser.ai_app(created["secret"].as_str().unwrap());

    let saved = app.call("save_note", json!({ "text": "Alarm code" })).await.unwrap();
    let main = format!("Personal ({})", personal.rsplit('/').next().unwrap());
    let saved = &saved["note"];
    assert_eq!(saved["workspace"], main);
    let shelf = json!([{ "count": 1, "place": ["House"] }]);
    let item = json!({ "name": "Alarm", "stock": shelf, "workspace": "family" });
    let item = app.call("save_item", item).await.unwrap();
    assert_eq!(item["workspace"], "Family");
    let change = json!({ "item_id": item["id"], "stock": [{ "count": 2, "place": ["House"] }] });
    assert_eq!(app.call("update_stock", change).await.unwrap()["workspace"], "Family");

    let question = json!({ "question": "alarm" });
    let found = app.call("search", question).await.unwrap();
    assert_eq!(found["notes"].as_array().unwrap().len(), 2);
    let question = json!({ "question": "alarm", "workspace": "Family" });
    let found = app.call("search", question).await.unwrap();
    assert_eq!(texts(&found["notes"]), ["Alarm"]);

    let unclear = json!({ "text": "Bins", "workspace": "Personal" });
    assert!(app.call("save_note", unclear).await.unwrap_err().contains(&main));

    let to_family = json!({ "id": saved["id"], "workspace": "family" });
    for _ in 0..2 {
        let moved = app.call("move_to_workspace", to_family.clone()).await.unwrap();
        assert_eq!((&moved["id"], &moved["workspace"]), (&saved["id"], &json!("Family")));
    }
    // It moved, but the app may still be asked to save the same again.
    let again = json!({ "text": "Alarm code", "even_if_similar": true });
    let again = app.call("save_note", again).await.unwrap();
    assert_eq!(again["note"]["workspace"], main);
}

#[tokio::test]
async fn a_deleted_token_stops_working() {
    let database = TestDatabase::sqlite();
    let tesseract = database.open("model").await;
    let user = tesseract.create_user("Ada").await.unwrap();
    let (mut browser, workspace) = signed_in(&tesseract, &user).await;
    let mut app = connect(&mut browser, &workspace, false).await;
    app.request("tools/list", json!({})).await.ok();

    let tokens = browser.get("/api/access-tokens").await.ok();
    assert_eq!(tokens[0]["workspace_name"], "Personal");
    assert!(tokens[0]["last_used_at"].is_string());
    let token = format!("/api/access-tokens/{}", tokens[0]["id"].as_str().unwrap());
    assert_eq!(browser.delete(&token).await.status, StatusCode::NO_CONTENT);

    let answer = app.request("tools/list", json!({})).await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
}
