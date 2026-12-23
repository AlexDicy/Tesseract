//! Moving from SQLite to PostgreSQL.

use std::slice;

use sha2::{Digest, Sha256};
use tesseract_core::{
    AccessTokenId, AppAccess, AppRights, Checksum, Draft, Error, Location, PhotoId, Place, PlaceId,
    RecordId, SignInMethod, Stock, Tesseract, WorkspaceAccess, WorkspaceId,
};
use tesseract_storage::copy_to_postgres;
use tesseract_testing::{LABEL, TestDatabase};

#[tokio::test]
#[ignore = "needs a PostgreSQL server at TEST_POSTGRES_URL"]
async fn everything_moves_to_postgres() {
    let (old_database, new_database) = (TestDatabase::sqlite(), TestDatabase::postgres().await);
    let old = old_database.open("model").await;
    let user = old.create_user("Ada").await.unwrap();
    let personal = old.open_workspaces(&user).await.unwrap().remove(0);
    let family = old.create_workspace(&user, WorkspaceId::generate(), "Family").await.unwrap();
    let family = old.open_workspace(&user, family.workspace.id).await.unwrap();
    let (credential_id, credential) = ("id".to_owned(), "{\"key\": 1}".to_owned());
    let passkey = SignInMethod::Passkey { credential_id, credential };
    let sign_in = old.add_sign_in(&user, passkey, "Phone", None).await.unwrap();
    let session = old.start_session(&user, &sign_in, None).await.unwrap();
    let (invitation, _) = old.invite(&user).await.unwrap();
    let rights = AppRights {
        read_only: true,
        can_change_texts: false,
        can_see_photos: true,
        can_delete_and_restore: false,
        can_move: true,
    };
    let for_app = AppAccess::new(personal.clone(), vec![family], rights);
    let id = AccessTokenId::generate();
    let (token, _) = old.create_access_token(&user, &for_app, id, "App").await.unwrap();
    let app = old.connect_app(&user, &for_app, "https://app.example", "App").await.unwrap();
    let drill = save_drill(&old, &personal).await;
    let trashed = old.save(&personal, RecordId::generate(), note("“Città”\n\\x")).await.unwrap();
    old.delete(&personal, trashed.id).await.unwrap();

    let (from, to) = (old_database.sqlite_storage().await, new_database.postgres_storage().await);
    assert_eq!(copy_to_postgres(&from, &to).await.unwrap(), 2);
    assert!(matches!(copy_to_postgres(&from, &to).await, Err(Error::Invalid(_))));

    let new = new_database.open("model").await;
    assert_eq!(new.people().await.unwrap(), old.people().await.unwrap());
    assert_eq!(new.workspaces(&user).await.unwrap(), old.workspaces(&user).await.unwrap());
    assert_eq!(new.passkey("id").await.unwrap(), old.passkey("id").await.unwrap());
    assert_eq!(new.session(&session).await.unwrap(), old.session(&session).await.unwrap());
    assert_eq!(new.invitation(&invitation).await.unwrap().user, user);
    let tokens = new.access_tokens(&user).await.unwrap();
    assert_eq!(tokens, old.access_tokens(&user).await.unwrap());
    assert_eq!(new.open_with_token(&token).await.unwrap().rights(), rights);
    new.refresh_app("https://app.example", &app.refresh).await.unwrap();

    let workspaces = slice::from_ref(&personal);
    for tesseract in [&old, &new] {
        for question in ["holes", "striped"] {
            let hits = tesseract.search(workspaces, question, 5).await.unwrap();
            assert_eq!(hits[0].record.id, drill, "{question}");
        }
        assert_eq!(tesseract.refresh_embeddings().await.unwrap(), 0);
        assert_eq!(tesseract.embed_photos().await.unwrap(), 0);
    }
    let record = new.record(&personal, drill).await.unwrap();
    assert_eq!(record, old.record(&personal, drill).await.unwrap());
    let versions = new.versions(&personal, drill).await.unwrap();
    assert_eq!(versions, old.versions(&personal, drill).await.unwrap());
    let codes = new.codes(workspaces, &[drill]).await.unwrap();
    assert_eq!(codes, old.codes(workspaces, &[drill]).await.unwrap());
    let shelf = record.stock[0].place.unwrap();
    let places = new.places(&personal).await.unwrap();
    assert_eq!(places.path(shelf), ["House", "Shelf"]);
    let house = places.iter().find(|place| place.parent.is_none()).unwrap();
    assert_eq!(house.location, Some(Location::new(10.123_456_7, -20.0).unwrap()));
    let trash = new.trash(workspaces, None, 5).await.unwrap();
    assert_eq!(trash, old.trash(workspaces, None, 5).await.unwrap());
    new_database.remove().await;
}

fn note(text: &str) -> Draft {
    Draft { text: text.to_owned(), ..Draft::default() }
}

/// On a shelf that is older than the house it is in, with codes from a photo and a version.
async fn save_drill(tesseract: &Tesseract, access: &WorkspaceAccess) -> RecordId {
    let shelf = tesseract.place_named(access, &["Shelf".to_owned()]).await.unwrap();
    let house = Place {
        id: PlaceId::generate(),
        parent: None,
        name: "House".to_owned(),
        location: Some(Location::new(10.123_456_7, -20.0).unwrap()),
    };
    let house = tesseract.add_place(access, house).await.unwrap().id;
    tesseract.change_place(access, shelf, "Shelf", Some(house)).await.unwrap();
    let photo = PhotoId::generate();
    tesseract.start_photo(access, photo).await.unwrap();
    tesseract.receive_photo(access, photo, 0, LABEL.to_vec()).await.unwrap();
    let checksum = Checksum(Sha256::digest(LABEL).into());
    tesseract.finish_photo(access, photo, checksum).await.unwrap();
    let stock = vec![Stock { count: 2, place: Some(shelf) }];
    let drill = Draft { photos: vec![photo], stock, ..note("Drill") };
    assert_eq!(tesseract.embed_photos().await.unwrap(), 1);
    let id = tesseract.save(access, RecordId::generate(), drill.clone()).await.unwrap().id;
    let context = Some("Makes holes".to_owned());
    tesseract.update(access, id, Draft { context, ..drill }).await.unwrap();
    assert_eq!(tesseract.read_photos().await.unwrap(), 1);
    id
}
