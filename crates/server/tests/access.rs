//! Goes through the API's own description, so new endpoints are covered as well.

mod common;

use axum::http::{Method, StatusCode};
use common::Browser;
use common::oauth_app::OAuthApp;
use serde_json::{Value, json};
use tesseract_core::{Draft, PhotoId, RecordId, UserId};
use tesseract_testing::{TestDatabase, test_on_each_database};

test_on_each_database!(
    everything_else_needs_a_session,
    only_administrators_manage_people,
    other_workspaces_do_not_exist,
);

struct Endpoint {
    method: Method,
    path: String,
    is_public: bool,
}

fn endpoints() -> Vec<Endpoint> {
    let description = serde_json::to_value(tesseract_server::openapi()).unwrap();
    let paths = description["paths"].as_object().unwrap();
    let endpoints = paths.iter().flat_map(|(path, operations)| {
        operations.as_object().unwrap().iter().map(|(method, operation)| Endpoint {
            method: method.to_uppercase().parse().unwrap(),
            path: path.clone(),
            is_public: operation["security"] == json!([{}]),
        })
    });
    endpoints.collect()
}

async fn everything_else_needs_a_session(database: &TestDatabase) {
    const PUBLIC: [&str; 10] = [
        "/api/health",
        "/api/invitation",
        "/api/registration",
        "/api/sign-in",
        "/api/sign-in/passkey",
        "/api/sign-in/passkey/options",
        "/api/sign-in/provider",
        "/api/sign-in/provider/callback",
        "/api/sign-out",
        "/api/token",
    ];
    let mut stranger = Browser::new(&database.open("model").await, None);
    for Endpoint { method, path, is_public } in endpoints() {
        assert_eq!(is_public, PUBLIC.contains(&path.as_str()), "{path}");
        // Finishing a passkey needs the secret of an attempt that somebody was allowed to start.
        if is_public || path == "/api/sign-ins/passkey" {
            continue;
        }
        let answer = stranger.send(method.clone(), &path, Some(json!({}))).await;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
}

async fn only_administrators_manage_people(database: &TestDatabase) {
    let tesseract = database.open("model").await;
    let ada = tesseract.create_user("Ada").await.unwrap();
    let ben = tesseract.create_user("Ben").await.unwrap();
    let mut ben = Browser::new(&tesseract, None).signed_in_as(&tesseract, &ben).await;
    let mut endpoints = endpoints();
    endpoints.retain(|endpoint| endpoint.path.starts_with("/api/people"));
    assert!(!endpoints.is_empty());
    let body = json!({ "id": UserId::generate().to_string(), "name": "Eve" });
    for Endpoint { method, path, .. } in endpoints {
        let path = path.replace("{user_id}", &ada.id.to_string());
        let answer = ben.send(method.clone(), &path, Some(body.clone())).await;
        assert_eq!(answer.code(), "not_allowed", "{method} {path}");
    }
    assert_eq!(tesseract.people().await.unwrap().len(), 2);
}

async fn other_workspaces_do_not_exist(database: &TestDatabase) {
    let tesseract = database.open("model").await;
    let ada = tesseract.create_user("Ada").await.unwrap();
    let ben = tesseract.create_user("Ben").await.unwrap();
    let workspace = tesseract.workspaces(&ada).await.unwrap().remove(0).workspace;
    let access = tesseract.open_workspace(&ada, workspace.id).await.unwrap();
    let place = tesseract.place_named(&access, &["House".to_owned()]).await.unwrap();
    let photo = PhotoId::generate();
    tesseract.start_photo(&access, photo).await.unwrap();
    let draft = Draft { text: "Party on Friday".to_owned(), ..Draft::default() };
    let record = tesseract.save(&access, RecordId::generate(), draft).await.unwrap();

    let browser = Browser::new(&tesseract, None);
    let mut ada = browser.signed_in_as(&tesseract, &ada).await;
    let ben_id = ben.id.to_string();
    let mut ben = browser.signed_in_as(&tesseract, &ben).await;
    let bens_workspace = ben.get("/api/workspaces").await.ok()[0]["id"].clone();
    let body = json!({
        "id": RecordId::generate().to_string(),
        "text": "No party",
        "question": "party",
        "role": "owner",
        "workspace_id": bens_workspace,
    });
    let mut endpoints = endpoints();
    endpoints.retain(|endpoint| endpoint.path.contains("{workspace_id}"));
    assert!(!endpoints.is_empty());
    for Endpoint { method, path, .. } in endpoints {
        let path = path
            .replace("{workspace_id}", &workspace.id.to_string())
            .replace("{record_id}", &record.id.to_string())
            .replace("{place_id}", &place.to_string())
            .replace("{photo_id}", &photo.to_string())
            .replace("{code_id}", &photo.to_string())
            .replace("{user_id}", &ben_id);
        let answer = ben.send(method.clone(), &path, Some(body.clone())).await;
        assert_eq!(answer.status, StatusCode::NOT_FOUND, "{method} {path}");
        assert_eq!(answer.body["message"], "workspace not found", "{method} {path}");
    }

    assert_eq!(ben.get(&format!("/api/places/{place}")).await.code(), "not_found");

    // Nor can they be named next to one's own.
    let own = format!("/api/workspaces/{}", bens_workspace.as_str().unwrap());
    let note = json!({ "id": RecordId::generate().to_string(), "text": "No party" });
    let note = ben.post(&format!("{own}/records"), note).await.ok();
    let move_note = format!("{own}/records/{}/move", note["id"].as_str().unwrap());
    let token = json!({
        "id": RecordId::generate().to_string(),
        "name": "App",
        "read_only": true,
        "other_workspace_ids": [workspace.id.to_string()],
    });
    let app = OAuthApp::start().await;
    let authorization = format!("{own}/authorizations?{}", app.request("https://app.example/back"));
    for (path, body) in [
        (move_note, json!({ "workspace_id": workspace.id.to_string() })),
        (format!("{own}/access-tokens"), token.clone()),
        (authorization, token),
    ] {
        let answer = ben.post(&path, body).await;
        assert_eq!(answer.body["message"], "workspace not found", "{path}");
    }
    let found = ben.post("/api/search", json!({ "question": "party" })).await.ok();
    assert_eq!(found["records"], json!([note]));
    let ids = json!({ "ids": [record.id.to_string(), note["id"]] });
    assert_eq!(ben.post("/api/records", ids).await.ok()["records"], json!([note]));

    let path = format!("/api/workspaces/{}/records", workspace.id);
    let records: Value = ada.get(&path).await.ok();
    assert_eq!(records["records"][0]["text"], "Party on Friday");
    assert_eq!(records["records"].as_array().unwrap().len(), 1);
}
