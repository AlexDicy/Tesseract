//! `web/e2e` tests the page itself, because it is not part of every build.

mod common;

use axum::http::StatusCode;
use common::Browser;
use serde_json::json;
use tesseract_testing::{TestDatabase, test_on_each_database};

test_on_each_database!(
    unknown_api_addresses_do_not_answer_with_the_page,
    asks_to_share_again_when_the_browser_did_not_receive_it,
);

async fn unknown_api_addresses_do_not_answer_with_the_page(database: &TestDatabase) {
    let mut browser = Browser::new(&database.open("model-a").await, None);
    let answer = browser.get("/api/unknown").await;
    assert_eq!((answer.status, answer.code()), (StatusCode::NOT_FOUND, "not_found"));
}

async fn asks_to_share_again_when_the_browser_did_not_receive_it(database: &TestDatabase) {
    let mut browser = Browser::new(&database.open("model-a").await, None);
    let answer = browser.post("/share", json!({})).await;
    assert_eq!((answer.status, answer.location()), (StatusCode::SEE_OTHER, "/share"));
}
