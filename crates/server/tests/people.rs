mod common;

use axum::http::StatusCode;
use common::{ADDRESS, Browser};
use serde_json::{Value, json};
use tesseract_core::{Role, SignInMethod, Token, UserId};
use tesseract_testing::{TestDatabase, test_on_each_database};

test_on_each_database!(
    an_administrator_invites_people,
    an_unused_invitation_can_be_withdrawn,
    a_new_name_changes_nothing_else,
);

fn token(invitation: &Value) -> Token {
    let link = invitation["link"].as_str().unwrap();
    let secret = link.strip_prefix(&format!("{ADDRESS}/welcome#")).unwrap();
    Token::from(secret.to_owned())
}

async fn an_administrator_invites_people(database: &TestDatabase) {
    let tesseract = database.open("model").await;
    let ada = tesseract.create_user("Ada").await.unwrap();
    let mut ada = Browser::new(&tesseract, None).signed_in_as(&tesseract, &ada).await;
    assert_eq!(ada.get("/api/me").await.ok()["is_administrator"], true);

    let new = json!({ "id": UserId::generate().to_string(), "name": "Ben" });
    let lost = ada.post("/api/people", new.clone()).await.ok();
    let invitation = ada.post("/api/people", new.clone()).await.ok();
    assert_eq!(invitation["user_name"], "Ben");
    assert!(tesseract.invitation(&token(&lost)).await.is_err());
    let same_name = json!({ "id": UserId::generate().to_string(), "name": "ben" });
    assert_eq!(ada.post("/api/people", same_name).await.code(), "already_exists");
    let people = ada.get("/api/people").await.ok();
    let invited = json!({
        "id": new["id"],
        "name": "Ben",
        "is_administrator": false,
        "can_sign_in": false,
        "invited_until": invitation["expires_at"],
    });
    assert_eq!(people[1], invited);
    assert_eq!(people.as_array().unwrap().len(), 2);

    let invitation = token(&invitation);
    let ben = tesseract.invitation(&invitation).await.unwrap().user;
    let account = SignInMethod::Account { issuer: "id".to_owned(), subject: "1".to_owned() };
    tesseract.add_sign_in(&ben, account, "Phone", Some(&invitation)).await.unwrap();
    let path = format!("/api/people/{}", ben.id);
    assert_eq!(ada.delete(&path).await.code(), "invalid");
    let ben_now = ada.get("/api/people").await.ok()[1].clone();
    assert_eq!((&ben_now["can_sign_in"], &ben_now["invited_until"]), (&json!(true), &Value::Null));

    let again = ada.post(&format!("{path}/invitation"), Value::Null).await.ok();
    assert_eq!(tesseract.invitation(&token(&again)).await.unwrap().user, ben);
}

async fn an_unused_invitation_can_be_withdrawn(database: &TestDatabase) {
    let tesseract = database.open("model").await;
    let ada = tesseract.create_user("Ada").await.unwrap();
    let mut browser = Browser::new(&tesseract, None).signed_in_as(&tesseract, &ada).await;
    let id = UserId::generate();
    let new = json!({ "id": id.to_string(), "name": "Bem" });
    let invitation = browser.post("/api/people", new).await.ok();

    let path = format!("/api/people/{id}");
    assert_eq!(browser.delete(&path).await.status, StatusCode::NO_CONTENT);
    assert_eq!(browser.delete(&path).await.code(), "not_found");
    assert!(tesseract.invitation(&token(&invitation)).await.is_err());
    assert_eq!(tesseract.workspaces(&ada).await.unwrap().len(), 1);
}

async fn a_new_name_changes_nothing_else(database: &TestDatabase) {
    let tesseract = database.open("model").await;
    let ada = tesseract.create_user("Ada").await.unwrap();
    let ben = tesseract.create_user("Ben").await.unwrap();
    let workspace = tesseract.open_workspaces(&ada).await.unwrap().remove(0);
    tesseract.share_workspace(&workspace, &ben, Role::Reader).await.unwrap();
    let browser = Browser::new(&tesseract, None);
    let mut ada = browser.signed_in_as(&tesseract, &ada).await;
    let mut ben = browser.signed_in_as(&tesseract, &ben).await;

    let mut rename = async |name| ben.put("/api/me", json!({ "name": name })).await;
    assert_eq!(rename("ada").await.code(), "already_exists");
    assert_eq!(rename(" ").await.code(), "invalid");
    rename("Benedict").await.ok();
    assert_eq!(rename("benedict").await.ok()["name"], "benedict");
    assert_eq!(ben.get("/api/me").await.ok()["name"], "benedict");
    assert_eq!(ben.get("/api/workspaces").await.ok().as_array().unwrap().len(), 2);

    // Someone else may take the old name, but not what was shared with it.
    tesseract.create_user("Ben").await.unwrap();
    let path = format!("/api/workspaces/{}/members", workspace.workspace().id);
    let member = ada.get(&path).await.ok()[1].clone();
    assert_eq!(member["user_name"], "benedict");
    let member = format!("{path}/{}", member["user_id"].as_str().unwrap());
    ada.delete(&member).await.ok();
    assert_eq!(ben.get("/api/workspaces").await.ok().as_array().unwrap().len(), 1);
    let shared = json!({ "user_name": "BENEDICT", "role": "reader" });
    ada.post(&path, shared).await.ok();
    assert_eq!(ben.get("/api/workspaces").await.ok().as_array().unwrap().len(), 2);
}
