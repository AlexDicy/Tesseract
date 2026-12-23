//! The core and the database together.

use sha2::{Digest, Sha256};
use tesseract_core::{
    AccessTokenId, AppTokens, Checksum, Draft, Embedding, Error, Location, PhotoId, PhotoSize,
    Place, PlaceId, Places, Record, RecordId, Role, SignInMethod, Stock, Tesseract, Token,
    TokenHash, User, WorkspaceAccess,
};
use tesseract_testing::{PHOTO, TestDatabase, test_on_each_database};
use time::{Duration, OffsetDateTime};

test_on_each_database!(
    workspaces_are_separate,
    roles_limit_what_a_member_can_do,
    words_follow_every_change,
    a_repeated_save_changes_nothing,
    a_new_model_gets_new_vectors,
    an_edited_record_gets_no_outdated_vector,
    refuses_what_it_should_not_store,
    lists_records_page_by_page,
    items_are_found_by_their_place,
    a_place_keeps_its_contents,
    places_are_found_or_added_by_name,
    a_photo_belongs_to_one_record,
    unused_photos_are_deleted,
    an_invitation_works_once_until_it_expires,
    sessions_end_with_their_way_to_sign_in,
    an_access_token_opens_one_workspace,
    an_app_can_repeat_a_refresh_until_it_has_the_answer,
    an_app_that_stops_refreshing_loses_access,
);

async fn user_with_workspace(tesseract: &Tesseract, name: &str) -> (User, WorkspaceAccess) {
    let user = tesseract.create_user(name).await.unwrap();
    let id = tesseract.workspaces(&user).await.unwrap()[0].workspace.id;
    let access = tesseract.open_workspace(&user, id).await.unwrap();
    (user, access)
}

fn note(text: &str) -> Draft {
    Draft { text: text.to_owned(), ..Draft::default() }
}

async fn best(tesseract: &Tesseract, access: &WorkspaceAccess, question: &str) -> Record {
    let mut hits = tesseract.search(access, question, 1).await.unwrap();
    hits.pop().expect("a record").record
}

async fn workspaces_are_separate(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, ada) = user_with_workspace(&tesseract, "Ada").await;
    let (ben_user, ben) = user_with_workspace(&tesseract, "Ben").await;
    let secret = tesseract.save(&ada, RecordId::generate(), note("Party on Friday")).await.unwrap();

    let opened = tesseract.open_workspace(&ben_user, ada.workspace().id).await;
    assert!(matches!(opened, Err(Error::NotFound(_))));

    assert!(tesseract.search(&ben, "party", 10).await.unwrap().is_empty());
    assert!(tesseract.recent(&ben, None, None, 10).await.unwrap().is_empty());
    let read = tesseract.record(&ben, secret.id).await;
    assert!(matches!(read, Err(Error::NotFound(_))));
    let changed = tesseract.update(&ben, secret.id, note("No party")).await;
    assert!(matches!(changed, Err(Error::NotFound(_))));
    let deleted = tesseract.delete(&ben, secret.id).await;
    assert!(matches!(deleted, Err(Error::NotFound(_))));

    assert_eq!(tesseract.record(&ada, secret.id).await.unwrap(), secret);
}

async fn roles_limit_what_a_member_can_do(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (ada_user, ada) = user_with_workspace(&tesseract, "Ada").await;
    let (ben_user, _) = user_with_workspace(&tesseract, "Ben").await;
    let id = ada.workspace().id;
    let saved =
        tesseract.save(&ada, RecordId::generate(), note("Bins go out on Monday")).await.unwrap();

    tesseract.share_workspace(&ada, &ben_user, Role::Reader).await.unwrap();
    let reader = tesseract.open_workspace(&ben_user, id).await.unwrap();
    assert_eq!(best(&tesseract, &reader, "bins").await, saved);
    let written =
        tesseract.save(&reader, RecordId::generate(), note("Bins go out on Tuesday")).await;
    assert!(matches!(written, Err(Error::NotAllowed)));
    let deleted = tesseract.delete(&reader, saved.id).await;
    assert!(matches!(deleted, Err(Error::NotAllowed)));

    tesseract.share_workspace(&ada, &ben_user, Role::Editor).await.unwrap();
    let editor = tesseract.open_workspace(&ben_user, id).await.unwrap();
    tesseract.save(&editor, RecordId::generate(), note("Bins go out on Tuesday")).await.unwrap();
    let shared = tesseract.share_workspace(&editor, &ben_user, Role::Owner).await;
    assert!(matches!(shared, Err(Error::NotAllowed)));

    let names = tesseract.members(&editor).await.unwrap().into_iter().map(|m| m.user.name);
    assert_eq!(names.collect::<Vec<_>>(), ["Ada", "Ben"]);
    tesseract.remove_member(&ada, &ben_user).await.unwrap();
    let opened = tesseract.open_workspace(&ben_user, id).await;
    assert!(matches!(opened, Err(Error::NotFound(_))));

    let demoted = tesseract.share_workspace(&ada, &ada_user, Role::Reader).await;
    assert!(matches!(demoted, Err(Error::Invalid(_))));
}

async fn words_follow_every_change(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;
    let coffee = Draft {
        text: "The good espresso place".to_owned(),
        context: Some("Caffè near the station".to_owned()),
        ..Draft::default()
    };
    let coffee = tesseract.save(&access, RecordId::generate(), coffee).await.unwrap();
    let other = tesseract
        .save(&access, RecordId::generate(), note("Library card number 4711"))
        .await
        .unwrap();

    assert_eq!(best(&tesseract, &access, "CAFFE NOT \"near").await, coffee);
    assert_eq!(best(&tesseract, &access, "4711").await, other);

    let moved = tesseract.update(&access, coffee.id, note("Good tea place")).await.unwrap();
    assert_eq!(moved.created_at, coffee.created_at);
    assert_eq!(best(&tesseract, &access, "tea").await, moved);
    // The old word no longer counts, so the newest record comes first.
    assert_eq!(best(&tesseract, &access, "caffe").await, other);

    tesseract.delete(&access, coffee.id).await.unwrap();
    assert_eq!(best(&tesseract, &access, "tea").await, other);
}

async fn a_repeated_save_changes_nothing(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, ada) = user_with_workspace(&tesseract, "Ada").await;
    let (_, ben) = user_with_workspace(&tesseract, "Ben").await;
    let id = RecordId::generate();

    let first = tesseract.save(&ada, id, note("Water the plants")).await.unwrap();
    let second = tesseract.save(&ada, id, note("Water the plants")).await.unwrap();
    assert_eq!(second, first);
    assert_eq!(tesseract.recent(&ada, None, None, 10).await.unwrap(), [first]);

    let elsewhere = tesseract.save(&ben, id, note("Water the plants")).await;
    assert!(matches!(elsewhere, Err(Error::AlreadyExists(_))));
}

async fn a_new_model_gets_new_vectors(database: &TestDatabase) {
    let old = database.open("old").await;
    let (_, access) = user_with_workspace(&old, "Ada").await;
    old.save(&access, RecordId::generate(), note("Spare fuses are in the hall")).await.unwrap();
    // No word in common, so only a vector can find the note.
    let finds = async |tesseract: &Tesseract| {
        !tesseract.search(&access, "electricity", 1).await.unwrap().is_empty()
    };

    let new = database.open("new").await;
    assert!(finds(&old).await && !finds(&new).await);
    assert_eq!(new.refresh_embeddings().await.unwrap(), 1);
    assert!(finds(&new).await && !finds(&old).await);
    assert_eq!(new.refresh_embeddings().await.unwrap(), 0);
}

async fn an_edited_record_gets_no_outdated_vector(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;
    let before = tesseract.save(&access, RecordId::generate(), note("Blue paint")).await.unwrap();
    let after = tesseract.update(&access, before.id, note("Red paint")).await.unwrap();

    let storage = database.storage().await;
    let embedding = Embedding { model: "new", vector: &[1.0, 0.0] };
    storage.set_embedding(&before, embedding).await.unwrap();
    assert_eq!(storage.records_without_embedding("new", 10).await.unwrap(), [after]);
}

async fn refuses_what_it_should_not_store(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;

    let phrase = Draft { context: Some("abandon ".repeat(12)), ..note("Backup") };
    let saved = tesseract.save(&access, RecordId::generate(), phrase).await;
    assert!(matches!(saved, Err(Error::ContainsSecret(_))));
    let saved = tesseract.save(&access, RecordId::generate(), note("  ")).await;
    assert!(matches!(saved, Err(Error::Invalid(_))));
    assert!(tesseract.recent(&access, None, None, 10).await.unwrap().is_empty());

    let duplicate = tesseract.create_user("ADA").await;
    assert!(matches!(duplicate, Err(Error::AlreadyExists(_))));
}

async fn lists_records_page_by_page(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;
    let mut saved = Vec::new();
    for text in ["one", "two", "three"] {
        saved.push(tesseract.save(&access, RecordId::generate(), note(text)).await.unwrap());
    }
    let [first, second, third] = saved.try_into().unwrap();

    assert_eq!(tesseract.recent(&access, None, None, 2).await.unwrap(), [third, second.clone()]);
    let position = second.position();
    tesseract.delete(&access, second.id).await.unwrap();
    assert_eq!(tesseract.recent(&access, None, Some(position), 2).await.unwrap(), [first]);
}

fn item(name: &str, stock: &[(u32, Option<PlaceId>)]) -> Draft {
    let stock = stock.iter().map(|&(count, place)| Stock { count, place }).collect();
    Draft { stock, ..note(name) }
}

fn path(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

async fn items_are_found_by_their_place(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;
    let shelf = tesseract.place_named(&access, &path(&["House", "Cellar", "Shelf"])).await.unwrap();
    let garage = tesseract.place_named(&access, &path(&["House", "Garage"])).await.unwrap();

    let screws = item("Screws", &[(200, Some(garage)), (0, Some(shelf)), (5, None)]);
    let screws = tesseract.save(&access, RecordId::generate(), screws).await.unwrap();
    let jam = item("Jam", &[(3, Some(shelf))]);
    let jam = tesseract.save(&access, RecordId::generate(), jam).await.unwrap();
    tesseract.save(&access, RecordId::generate(), note("Bins go out on Monday")).await.unwrap();
    assert_eq!(tesseract.record(&access, screws.id).await.unwrap(), screws);

    assert_eq!(best(&tesseract, &access, "what is in the garage").await, screws);
    let cellar = tesseract.place_named(&access, &path(&["House", "Cellar"])).await.unwrap();
    let inside = tesseract.recent(&access, Some(cellar), None, 10).await.unwrap();
    assert_eq!(inside, [jam.clone(), screws]);

    let moved = tesseract.update(&access, jam.id, item("Jam", &[(2, Some(garage))])).await.unwrap();
    assert_eq!(tesseract.record(&access, jam.id).await.unwrap(), moved);
    tesseract.change_place(&access, garage, "Shed", None).await.unwrap();
    assert_eq!(best(&tesseract, &access, "what is in the shed").await, moved);

    let (_, ben) = user_with_workspace(&tesseract, "Ben").await;
    let hidden = tesseract.save(&ben, RecordId::generate(), item("Jam", &[(1, Some(shelf))])).await;
    assert!(matches!(hidden, Err(Error::NotFound("place"))));
    assert!(tesseract.recent(&ben, None, None, 10).await.unwrap().is_empty());
    let twice = item("Jam", &[(1, Some(shelf)), (2, Some(shelf))]);
    let twice = tesseract.save(&access, RecordId::generate(), twice).await;
    assert!(matches!(twice, Err(Error::Invalid(_))));
}

async fn a_place_keeps_its_contents(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;
    let location = Location::new(10.0, 20.0).unwrap();
    let house = Place {
        id: PlaceId::generate(),
        parent: None,
        name: "House".to_owned(),
        location: Some(location),
    };
    let added = tesseract.add_place(&access, house.clone()).await.unwrap();
    assert_eq!(tesseract.add_place(&access, house.clone()).await.unwrap(), added);
    let room = tesseract.place_named(&access, &path(&["House", "Room"])).await.unwrap();
    let boxed = tesseract.place_named(&access, &path(&["House", "Room", "Box"])).await.unwrap();
    assert_eq!(tesseract.place_at(&access, location).await.unwrap(), Some(house.id));

    let same_name = Place { id: PlaceId::generate(), name: "HOUSE".to_owned(), ..house.clone() };
    let same_name = tesseract.add_place(&access, same_name).await;
    assert!(matches!(same_name, Err(Error::AlreadyExists(_))));
    let inside_itself = tesseract.change_place(&access, room, "Room", Some(boxed)).await;
    assert!(matches!(inside_itself, Err(Error::Invalid(_))));
    let removed = tesseract.remove_place(&access, room).await;
    assert!(matches!(removed, Err(Error::PlaceNotEmpty)));

    let jam = tesseract.save(&access, RecordId::generate(), item("Jam", &[(1, Some(boxed))])).await;
    let removed = tesseract.remove_place(&access, boxed).await;
    assert!(matches!(removed, Err(Error::PlaceNotEmpty)));
    tesseract.delete(&access, jam.unwrap().id).await.unwrap();
    tesseract.remove_place(&access, boxed).await.unwrap();

    let street = tesseract.place_named(&access, &path(&["Street"])).await.unwrap();
    let moved = tesseract.change_place(&access, house.id, "House", Some(street)).await.unwrap();
    assert_eq!(moved.location, None);
    let places = tesseract.places(&access).await.unwrap();
    assert_eq!(places.path(room), ["Street", "House", "Room"]);

    let (_, ben) = user_with_workspace(&tesseract, "Ben").await;
    let hidden = tesseract.change_place(&ben, room, "Mine", None).await;
    assert!(matches!(hidden, Err(Error::NotFound(_))));
    let outside = Place { id: PlaceId::generate(), parent: Some(room), location: None, ..house };
    let outside = tesseract.add_place(&ben, outside).await;
    assert!(matches!(outside, Err(Error::NotFound(_))));
    assert!(matches!(tesseract.remove_place(&ben, room).await, Err(Error::NotFound(_))));
    assert_eq!(tesseract.places(&ben).await.unwrap(), Places::default());
}

async fn places_are_found_or_added_by_name(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;
    let shelf = tesseract.place_named(&access, &path(&["House", "Shelf"])).await.unwrap();
    assert_eq!(tesseract.place_named(&access, &path(&["house ", "SHELF"])).await.unwrap(), shelf);
    let other = tesseract.place_named(&access, &path(&["Shed", "Shelf"])).await.unwrap();
    assert_ne!(other, shelf);
    assert_eq!(tesseract.places(&access).await.unwrap().iter().count(), 4);
}

async fn upload(tesseract: &Tesseract, access: &WorkspaceAccess) -> PhotoId {
    let id = PhotoId::generate();
    tesseract.start_photo(access, id).await.unwrap();
    tesseract.receive_photo(access, id, 0, PHOTO.to_vec()).await.unwrap();
    let checksum = Checksum(Sha256::digest(PHOTO).into());
    tesseract.finish_photo(access, id, checksum).await.unwrap();
    id
}

async fn a_photo_belongs_to_one_record(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, ada) = user_with_workspace(&tesseract, "Ada").await;
    let (_, ben) = user_with_workspace(&tesseract, "Ben").await;
    let with_photos = |photos: &[PhotoId]| Draft { photos: photos.to_vec(), ..note("Jam") };
    let [first, second] = [upload(&tesseract, &ada).await, upload(&tesseract, &ada).await];
    let unfinished = PhotoId::generate();
    tesseract.start_photo(&ada, unfinished).await.unwrap();

    let id = RecordId::generate();
    tesseract.save(&ada, id, with_photos(&[first, second])).await.unwrap();
    let swapped = tesseract.update(&ada, id, with_photos(&[second, first])).await.unwrap();
    assert_eq!(tesseract.record(&ada, id).await.unwrap(), swapped);

    for (access, photo) in [(&ada, first), (&ada, unfinished), (&ben, first)] {
        let saved = tesseract.save(access, RecordId::generate(), with_photos(&[photo])).await;
        assert!(matches!(saved, Err(Error::NotFound("photo"))));
    }
    assert!(!tesseract.read_photo(&ada, first, PhotoSize::Small).await.unwrap().is_empty());
    let hidden = tesseract.read_photo(&ben, first, PhotoSize::Small).await;
    assert!(matches!(hidden, Err(Error::NotFound(_))));
    assert!(matches!(tesseract.start_photo(&ben, first).await, Err(Error::AlreadyExists(_))));
}

async fn unused_photos_are_deleted(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;
    let [used, unused] = [upload(&tesseract, &access).await, upload(&tesseract, &access).await];
    let draft = Draft { photos: vec![used], ..note("Jam") };
    let record = tesseract.save(&access, RecordId::generate(), draft).await.unwrap();

    assert_eq!(tesseract.delete_unused_photos().await.unwrap(), 0);
    let storage = database.storage().await;
    let later = OffsetDateTime::now_utc() + Duration::DAY;
    assert_eq!(storage.discard_unused_photos(later).await.unwrap(), [unused]);
    // An interrupted run has not deleted it yet, but nobody can use it.
    let late = Draft { photos: vec![unused], ..note("Late") };
    let late = tesseract.save(&access, RecordId::generate(), late).await;
    assert!(matches!(late, Err(Error::NotFound(_))));

    tesseract.delete(&access, record.id).await.unwrap();
    assert_eq!(storage.discard_unused_photos(later).await.unwrap().len(), 2);
}

fn account(subject: &str) -> SignInMethod {
    SignInMethod::Account { issuer: "https://id.example".to_owned(), subject: subject.to_owned() }
}

async fn an_invitation_works_once_until_it_expires(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let ada = tesseract.create_user("Ada").await.unwrap();
    let (replaced, _) = tesseract.invite(&ada).await.unwrap();
    let (token, invitation) = tesseract.invite(&ada).await.unwrap();
    assert!(matches!(tesseract.invitation(&replaced).await, Err(Error::NotFound(_))));
    assert_eq!(tesseract.invitation(&token).await.unwrap(), invitation);

    let add = async |subject, token: &Token| {
        tesseract.add_sign_in(&ada, account(subject), "Ada's account", Some(token)).await
    };
    assert!(matches!(add("1", &replaced).await, Err(Error::NotFound(_))));
    add("1", &token).await.unwrap();
    assert!(matches!(add("2", &token).await, Err(Error::NotFound(_))));
    assert_eq!(tesseract.sign_ins(&ada).await.unwrap().len(), 1);

    let storage = database.storage().await;
    let hash = TokenHash([1; 32]);
    let later = invitation.expires_at;
    storage.set_invitation(&hash, &invitation).await.unwrap();
    assert!(storage.invitation(&hash, later - Duration::SECOND).await.unwrap().is_some());
    assert!(storage.invitation(&hash, later).await.unwrap().is_none());
}

async fn sessions_end_with_their_way_to_sign_in(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let ada = tesseract.create_user("Ada").await.unwrap();
    let phone = tesseract.add_sign_in(&ada, account("1"), "Phone", None).await.unwrap();
    let duplicate = tesseract.add_sign_in(&ada, account("1"), "Phone", None).await;
    assert!(matches!(duplicate, Err(Error::AlreadyExists(_))));
    let on_phone = tesseract.start_session(&ada, &phone, Some("Phone")).await.unwrap();
    let last = tesseract.remove_sign_in(&ada, phone.id).await;
    assert!(matches!(last, Err(Error::Invalid(_))));

    let laptop = tesseract.add_sign_in(&ada, account("2"), "Laptop", None).await.unwrap();
    let on_laptop = tesseract.start_session(&ada, &laptop, None).await.unwrap();
    tesseract.remove_sign_in(&ada, phone.id).await.unwrap();
    assert!(matches!(tesseract.session(&on_phone).await, Err(Error::NotFound(_))));
    let session = tesseract.session(&on_laptop).await.unwrap();
    assert_eq!(session.user, ada);

    // A sign-in that was removed in the meantime does not start a session.
    let late = tesseract.start_session(&ada, &phone, None).await;
    assert!(matches!(late, Err(Error::NotFound(_))));

    let storage = database.storage().await;
    assert!(storage.sessions(&ada, session.expires_at).await.unwrap().is_empty());
    assert_eq!(storage.sessions(&ada, session.created_at).await.unwrap(), [session]);
}

async fn an_access_token_opens_one_workspace(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (ada_user, ada) = user_with_workspace(&tesseract, "Ada").await;
    let (ben_user, _) = user_with_workspace(&tesseract, "Ben").await;
    let id = AccessTokenId::generate();
    let create = async |user, access, read_only| {
        tesseract.create_access_token(user, access, id, "Claude", read_only).await
    };

    let (unseen, _) = create(&ada_user, &ada, true).await.unwrap();
    let (token, created) = create(&ada_user, &ada, false).await.unwrap();
    assert!(matches!(tesseract.open_with_token(&unseen).await, Err(Error::NotFound(_))));
    assert_eq!(tesseract.access_tokens(&ada_user).await.unwrap(), [created]);
    let opened = tesseract.open_with_token(&token).await.unwrap();
    assert_eq!((opened.workspace(), opened.role()), (ada.workspace(), Role::Editor));
    assert!(tesseract.access_tokens(&ada_user).await.unwrap()[0].last_used_at.is_some());

    tesseract.share_workspace(&ada, &ben_user, Role::Reader).await.unwrap();
    let taken = create(&ben_user, &ada, false).await;
    assert!(matches!(taken, Err(Error::AlreadyExists(_))));
    let deleted = tesseract.delete_access_token(&ben_user, id).await;
    assert!(matches!(deleted, Err(Error::NotFound(_))));

    let id = AccessTokenId::generate();
    let (token, _) =
        tesseract.create_access_token(&ben_user, &ada, id, "Claude", false).await.unwrap();
    assert_eq!(tesseract.open_with_token(&token).await.unwrap().role(), Role::Reader);
    tesseract.remove_member(&ada, &ben_user).await.unwrap();
    assert!(matches!(tesseract.open_with_token(&token).await, Err(Error::NotFound(_))));
}

const APP: &str = "https://app.example/client.json";

/// As if the app had been connected for longer.
async fn pass_time(database: &TestDatabase, user: &User, tokens: &AppTokens, time: Duration) {
    let storage = database.storage().await;
    let mut token = storage.access_tokens(user.id).await.unwrap().remove(0);
    token.last_used_at = token.last_used_at.map(|used| used - time);
    let app = token.app.as_mut().unwrap();
    app.refreshed_at -= time;
    app.expires_at -= time;
    let hash = TokenHash(Sha256::digest(tokens.access.secret()).into());
    assert!(storage.set_access_token(user.id, &hash, &token).await.unwrap());
}

async fn an_app_can_repeat_a_refresh_until_it_has_the_answer(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (user, access) = user_with_workspace(&tesseract, "Ada").await;
    let first = tesseract.connect_app(&user, &access, APP, "App", false).await.unwrap();
    tesseract.open_with_token(&first.access).await.unwrap();
    let as_other = tesseract.refresh_app("https://b.example/client.json", &first.refresh).await;
    assert!(matches!(as_other, Err(Error::NotFound(_))));

    let second = tesseract.refresh_app(APP, &first.refresh).await.unwrap();
    assert!(matches!(tesseract.open_with_token(&first.access).await, Err(Error::NotFound(_))));
    pass_time(database, &user, &second, Duration::hours(2)).await;
    let repeated = tesseract.refresh_app(APP, &first.refresh).await.unwrap();
    assert_eq!(
        (repeated.access, repeated.refresh),
        (second.access.clone(), second.refresh.clone())
    );

    // Someone who still has the first one after that must have stolen it.
    tesseract.open_with_token(&second.access).await.unwrap();
    pass_time(database, &user, &second, Duration::minutes(2)).await;
    for token in [&first.refresh, &second.refresh] {
        let refused = tesseract.refresh_app(APP, token).await;
        assert!(matches!(refused, Err(Error::NotFound(_))));
    }
    assert!(tesseract.access_tokens(&user).await.unwrap().is_empty());
}

async fn an_app_that_stops_refreshing_loses_access(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (user, access) = user_with_workspace(&tesseract, "Ada").await;
    let first = tesseract.connect_app(&user, &access, APP, "App", false).await.unwrap();
    pass_time(database, &user, &first, Duration::hours(1)).await;
    assert!(matches!(tesseract.open_with_token(&first.access).await, Err(Error::NotFound(_))));
    let second = tesseract.refresh_app(APP, &first.refresh).await.unwrap();
    pass_time(database, &user, &second, Duration::days(91)).await;
    let refused = tesseract.refresh_app(APP, &second.refresh).await;
    assert!(matches!(refused, Err(Error::NotFound(_))));
}
