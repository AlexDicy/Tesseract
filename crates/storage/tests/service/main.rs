//! The core and the database together.

mod access_tokens;
mod photos;
mod places;
mod records;
mod search_models;
mod sign_in;
mod trash;
mod workspaces;

use std::slice;

use sha2::{Digest, Sha256};
use tesseract_core::{
    Checksum, Draft, PhotoId, PlaceId, Record, Stock, Tesseract, User, WorkspaceAccess, WorkspaceId,
};
use tesseract_testing::PHOTO;

async fn user_with_workspace(tesseract: &Tesseract, name: &str) -> (User, WorkspaceAccess) {
    let user = tesseract.create_user(name).await.unwrap();
    let id = tesseract.workspaces(&user).await.unwrap()[0].workspace.id;
    let access = tesseract.open_workspace(&user, id).await.unwrap();
    (user, access)
}

async fn add_workspace(tesseract: &Tesseract, user: &User, name: &str) -> WorkspaceAccess {
    let id = WorkspaceId::generate();
    tesseract.create_workspace(user, id, name).await.unwrap();
    tesseract.open_workspace(user, id).await.unwrap()
}

fn note(text: &str) -> Draft {
    Draft { text: text.to_owned(), ..Draft::default() }
}

fn item(name: &str, stock: &[(u32, Option<PlaceId>)]) -> Draft {
    let stock = stock.iter().map(|&(count, place)| Stock { count, place }).collect();
    Draft { stock, ..note(name) }
}

fn path(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

async fn best(tesseract: &Tesseract, access: &WorkspaceAccess, question: &str) -> Record {
    let mut hits = tesseract.search(slice::from_ref(access), question, 1).await.unwrap();
    hits.pop().expect("a record").record
}

async fn upload(tesseract: &Tesseract, access: &WorkspaceAccess) -> PhotoId {
    upload_file(tesseract, access, PHOTO).await
}

async fn upload_file(tesseract: &Tesseract, access: &WorkspaceAccess, photo: &[u8]) -> PhotoId {
    let id = PhotoId::generate();
    tesseract.start_photo(access, id).await.unwrap();
    tesseract.receive_photo(access, id, 0, photo.to_vec()).await.unwrap();
    let checksum = Checksum(Sha256::digest(photo).into());
    tesseract.finish_photo(access, id, checksum).await.unwrap();
    id
}
