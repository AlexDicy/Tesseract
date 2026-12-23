//! The core and the database together.

use std::collections::HashMap;
use std::pin::pin;
use std::slice;
use std::sync::Arc;
use std::time::Duration as StdDuration;

use async_trait::async_trait;
use sha2::{Digest, Sha256};
use tesseract_core::{
    AccessTokenId, AppAccess, AppRights, AppTokens, Checksum, Draft, Embedder, Embedding, Error,
    Location, PhotoId, PhotoSize, Place, PlaceId, Places, Record, RecordId, Result, Role,
    SignInMethod, Stock, Tesseract, Token, TokenHash, User, Version, WorkspaceAccess, WorkspaceId,
};
use tesseract_testing::{LABEL, PHOTO, SameForAll, TestDatabase, test_on_each_database};
use time::{Duration, OffsetDateTime};
use tokio::sync::Semaphore;
use tokio::time::timeout;

test_on_each_database!(
    workspaces_are_separate,
    a_search_ranks_several_workspaces_together,
    a_record_moves_with_its_photos_and_places,
    roles_limit_what_a_member_can_do,
    words_follow_every_change,
    earlier_versions_can_be_restored,
    a_restored_item_returns_to_its_places,
    changes_at_the_same_time_are_all_kept,
    a_repeated_save_changes_nothing,
    search_uses_the_old_model_until_the_new_one_is_ready,
    a_change_of_the_model_can_be_undone,
    a_change_of_the_model_waits_for_what_uses_the_old_one,
    an_edited_record_gets_no_outdated_vector,
    refuses_what_it_should_not_store,
    lists_records_page_by_page,
    items_are_found_by_their_place,
    similar_items_come_from_every_workspace,
    similar_notes_leave_out_items,
    a_place_keeps_its_contents,
    places_are_found_or_added_by_name,
    a_photo_belongs_to_one_record,
    an_item_is_found_by_the_code_in_its_photos,
    a_photo_that_cannot_be_read_is_given_up,
    a_record_is_found_by_what_its_photos_show,
    unused_photos_are_deleted,
    deleted_records_can_be_restored,
    the_trash_does_not_keep_places,
    old_trash_is_deleted_for_good,
    an_invitation_works_once_until_it_expires,
    only_unused_accounts_can_be_withdrawn,
    sessions_end_with_their_way_to_sign_in,
    an_access_token_opens_the_chosen_workspaces,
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
    let mut hits = tesseract.search(slice::from_ref(access), question, 1).await.unwrap();
    hits.pop().expect("a record").record
}

async fn workspaces_are_separate(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, ada) = user_with_workspace(&tesseract, "Ada").await;
    let (ben_user, ben) = user_with_workspace(&tesseract, "Ben").await;
    let secret = tesseract.save(&ada, RecordId::generate(), note("Party on Friday")).await.unwrap();

    let opened = tesseract.open_workspace(&ben_user, ada.workspace().id).await;
    assert!(matches!(opened, Err(Error::NotFound(_))));

    assert!(tesseract.search(slice::from_ref(&ben), "party", 10).await.unwrap().is_empty());
    assert!(tesseract.recent(&ben, None, None, 10).await.unwrap().is_empty());
    let read = tesseract.record(&ben, secret.id).await;
    assert!(matches!(read, Err(Error::NotFound(_))));
    let changed = tesseract.update(&ben, secret.id, note("No party")).await;
    assert!(matches!(changed, Err(Error::NotFound(_))));
    let deleted = tesseract.delete(&ben, secret.id).await;
    assert!(matches!(deleted, Err(Error::NotFound(_))));

    assert_eq!(tesseract.record(&ada, secret.id).await.unwrap(), secret);
}

async fn add_workspace(tesseract: &Tesseract, user: &User, name: &str) -> WorkspaceAccess {
    let id = WorkspaceId::generate();
    tesseract.create_workspace(user, id, name).await.unwrap();
    tesseract.open_workspace(user, id).await.unwrap()
}

async fn a_search_ranks_several_workspaces_together(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (user, personal) = user_with_workspace(&tesseract, "Ada").await;
    let family = add_workspace(&tesseract, &user, "Family").await;
    let (_, ben) = user_with_workspace(&tesseract, "Ben").await;
    let save = async |access, text| {
        tesseract.save(access, RecordId::generate(), note(text)).await.unwrap()
    };
    let second = save(&personal, "The long ladder is in the garage").await;
    let first = save(&family, "Ladder 4711 is behind the shed").await;
    let third = save(&personal, "Bins go out on Monday").await;
    save(&ben, "Ladder 4711 belongs to Ben").await;

    let all = tesseract.open_workspaces(&user).await.unwrap();
    let hits = tesseract.search(&all, "ladder 4711", 10).await.unwrap();
    let found = Vec::from_iter(hits.into_iter().map(|hit| hit.record));
    assert_eq!(found, [first.clone(), second, third]);
    assert_eq!(first.workspace, family.workspace().id);
}

async fn a_record_moves_with_its_photos_and_places(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (user, personal) = user_with_workspace(&tesseract, "Ada").await;
    let family = add_workspace(&tesseract, &user, "Family").await;
    let shelf = tesseract.place_named(&personal, &path(&["House", "Shelf"])).await.unwrap();
    let house = tesseract.place_named(&family, &path(&["house"])).await.unwrap();
    let photo = upload(&tesseract, &personal).await;
    let jam = Draft { photos: vec![photo], ..item("Jam", &[(3, Some(shelf)), (1, None)]) };
    let jam = tesseract.save(&personal, RecordId::generate(), jam).await.unwrap();

    let moved = tesseract.move_record(&personal, &family, jam.id).await.unwrap();
    assert_eq!(tesseract.move_record(&personal, &family, jam.id).await.unwrap(), moved);
    assert_eq!(tesseract.record(&family, jam.id).await.unwrap(), moved);
    assert!(matches!(tesseract.record(&personal, jam.id).await, Err(Error::NotFound(_))));
    let places = tesseract.places(&family).await.unwrap();
    let new_shelf = moved.stock[0].place.unwrap();
    assert_eq!(places.path(new_shelf), ["house", "Shelf"]);
    assert_eq!(places.get(new_shelf).unwrap().parent, Some(house));
    assert_eq!((moved.stock[0].count, moved.stock[1]), (3, Stock { count: 1, place: None }));
    assert_eq!(best(&tesseract, &family, "jam").await, moved);
    assert!(!tesseract.read_photo(&family, photo, PhotoSize::Small).await.unwrap().is_empty());
    // Nothing is left behind.
    assert!(tesseract.search(slice::from_ref(&personal), "jam", 1).await.unwrap().is_empty());
    let hidden = tesseract.read_photo(&personal, photo, PhotoSize::Small).await;
    assert!(matches!(hidden, Err(Error::NotFound(_))));
    tesseract.remove_place(&personal, shelf).await.unwrap();

    let (ben_user, ben) = user_with_workspace(&tesseract, "Ben").await;
    tesseract.share_workspace(&family, &ben_user, Role::Reader).await.unwrap();
    let as_reader = tesseract.open_workspace(&ben_user, moved.workspace).await.unwrap();
    let his = tesseract.save(&ben, RecordId::generate(), note("Bread")).await.unwrap();
    for (from, to, id) in [(&as_reader, &ben, jam.id), (&ben, &as_reader, his.id)] {
        let refused = tesseract.move_record(from, to, id).await;
        assert!(matches!(refused, Err(Error::NotAllowed)));
    }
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

fn texts(versions: &[Version]) -> Vec<&str> {
    versions.iter().map(|version| version.text.as_str()).collect()
}

async fn earlier_versions_can_be_restored(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, ada) = user_with_workspace(&tesseract, "Ada").await;
    let (_, ben) = user_with_workspace(&tesseract, "Ben").await;
    let photo = upload(&tesseract, &ada).await;
    let first = Draft { context: Some("Dentist".to_owned()), ..note("Appointment on Monday") };
    let first = tesseract.save(&ada, RecordId::generate(), first).await.unwrap();
    let id = first.id;
    assert!(tesseract.versions(&ada, id).await.unwrap().is_empty());

    let second = Draft { photos: vec![photo], ..note("Appointment on Friday") };
    for _ in 0..2 {
        tesseract.update(&ada, id, second.clone()).await.unwrap();
    }
    let versions = tesseract.versions(&ada, id).await.unwrap();
    assert_eq!(texts(&versions), [first.text.as_str()]);
    assert_eq!((&versions[0].context, versions[0].saved_at), (&first.context, first.updated_at));
    let hits = tesseract.search(slice::from_ref(&ada), "Monday", 10).await.unwrap();
    assert_eq!(Vec::from_iter(hits.iter().map(|hit| &hit.record.text)), [&second.text]);

    for _ in 0..2 {
        let restored = tesseract.restore_version(&ada, id, versions[0].id).await.unwrap();
        assert_eq!((&restored.text, &restored.context), (&first.text, &first.context));
        assert_eq!(restored.photos, [photo]);
        assert_eq!(tesseract.record(&ada, id).await.unwrap(), restored);
    }
    let versions = tesseract.versions(&ada, id).await.unwrap();
    assert_eq!(texts(&versions), [&second.text, &first.text]);

    let other = tesseract.save(&ada, RecordId::generate(), note("Bread")).await.unwrap();
    let foreign = tesseract.restore_version(&ada, other.id, versions[0].id).await;
    assert!(matches!(foreign, Err(Error::NotFound("version"))));
    assert!(matches!(tesseract.versions(&ben, id).await, Err(Error::NotFound("record"))));
    let hidden = tesseract.restore_version(&ben, id, versions[0].id).await;
    assert!(matches!(hidden, Err(Error::NotFound("record"))));
}

async fn a_restored_item_returns_to_its_places(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (user, personal) = user_with_workspace(&tesseract, "Ada").await;
    let family = add_workspace(&tesseract, &user, "Family").await;
    let house = tesseract.place_named(&personal, &path(&["House"])).await.unwrap();
    let shelf = tesseract.place_named(&personal, &path(&["House", "Shelf"])).await.unwrap();
    let before = item("Jam", &[(3, Some(shelf)), (2, Some(house)), (1, None)]);
    let jam = tesseract.save(&personal, RecordId::generate(), before.clone()).await.unwrap();
    tesseract.update(&personal, jam.id, item("Jam", &[(4, None)])).await.unwrap();
    tesseract.remove_place(&personal, shelf).await.unwrap();
    tesseract.change_place(&personal, house, "Home", None).await.unwrap();

    let version = &tesseract.versions(&personal, jam.id).await.unwrap()[0];
    let old_places = version.stock.iter().map(|stock| Some(stock.place.clone()?.path));
    let expected = [Some(path(&["House", "Shelf"])), Some(path(&["House"])), None];
    assert_eq!(Vec::from_iter(old_places), expected);

    tesseract.move_record(&personal, &family, jam.id).await.unwrap();
    let restored = tesseract.restore_version(&family, jam.id, version.id).await.unwrap();
    let places = tesseract.places(&family).await.unwrap();
    let stock = restored
        .stock
        .iter()
        .map(|stock| (stock.count, stock.place.map(|place| places.path(place).join(" > "))));
    let expected =
        [(3, Some("House > Shelf".to_owned())), (2, Some("House".to_owned())), (1, None)];
    assert_eq!(Vec::from_iter(stock), expected);

    let bread = item("Bread", &[(1, Some(house))]);
    let bread = tesseract.save(&personal, RecordId::generate(), bread).await.unwrap();
    tesseract.update(&personal, bread.id, item("Bread", &[(0, None)])).await.unwrap();
    let version = tesseract.versions(&personal, bread.id).await.unwrap()[0].id;
    tesseract.change_place(&personal, house, "Flat", None).await.unwrap();
    let restored = tesseract.restore_version(&personal, bread.id, version).await.unwrap();
    assert_eq!(restored.stock, bread.stock);
}

async fn changes_at_the_same_time_are_all_kept(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;
    let id = tesseract.save(&access, RecordId::generate(), note("0")).await.unwrap().id;
    let change = async |text| tesseract.update(&access, id, note(text)).await.unwrap();
    tokio::join!(change("1"), change("2"), change("3"));

    let versions = tesseract.versions(&access, id).await.unwrap();
    let now = tesseract.record(&access, id).await.unwrap().text;
    let mut all = texts(&versions);
    all.push(&now);
    all.sort_unstable();
    assert_eq!(all, ["0", "1", "2", "3"]);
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

/// How many records are found by their meaning. The question has no word in common with any.
async fn found_by_meaning(tesseract: &Tesseract, access: &WorkspaceAccess) -> usize {
    tesseract.search(slice::from_ref(access), "electricity", 10).await.unwrap().len()
}

async fn changing_model(
    database: &TestDatabase,
    from: &'static str,
    to: &'static str,
) -> Tesseract {
    database.open_with(SameForAll { model: to }, vec![Box::new(SameForAll { model: from })]).await
}

async fn search_uses_the_old_model_until_the_new_one_is_ready(database: &TestDatabase) {
    let old = database.open("old").await;
    let (_, access) = user_with_workspace(&old, "Ada").await;
    old.save(&access, RecordId::generate(), note("Spare fuses are in the hall")).await.unwrap();

    let changing = changing_model(database, "old", "new").await;
    changing.save(&access, RecordId::generate(), note("Blue paint")).await.unwrap();
    assert_eq!(found_by_meaning(&changing, &access).await, 2);

    assert_eq!(changing.refresh_embeddings().await.unwrap(), 2);
    assert_eq!(found_by_meaning(&changing, &access).await, 2);
    assert_eq!(found_by_meaning(&old, &access).await, 0);

    changing.save(&access, RecordId::generate(), note("Red paint")).await.unwrap();
    assert_eq!(changing.refresh_embeddings().await.unwrap(), 0);
    assert_eq!(found_by_meaning(&changing, &access).await, 3);
}

async fn a_change_of_the_model_can_be_undone(database: &TestDatabase) {
    let old = database.open("old").await;
    let (_, access) = user_with_workspace(&old, "Ada").await;
    old.save(&access, RecordId::generate(), note("Blue paint")).await.unwrap();
    let record = old.save(&access, RecordId::generate(), note("Red paint")).await.unwrap();
    let storage = database.storage().await;
    let embedding = Embedding { model: "new", vector: &[1.0, 0.0] };
    storage.set_embedding(&record, embedding).await.unwrap();

    let undone = changing_model(database, "new", "old").await;
    assert_eq!(found_by_meaning(&undone, &access).await, 2);
    assert_eq!(undone.refresh_embeddings().await.unwrap(), 0);
    let counts = storage.embedding_counts().await.unwrap();
    assert_eq!(counts, HashMap::from([("old".to_owned(), 2)]));
}

/// Waits before each vector until the test lets it continue.
struct Paused {
    waiting: Arc<Semaphore>,
    may_continue: Arc<Semaphore>,
}

impl Paused {
    async fn vector(&self) -> Result<Vec<f32>> {
        self.waiting.add_permits(1);
        self.may_continue.acquire().await.unwrap().forget();
        Ok(vec![1.0, 0.0])
    }
}

#[async_trait]
impl Embedder for Paused {
    fn model(&self) -> &str {
        "old"
    }

    async fn embed_record(&self, _: &str) -> Result<Vec<f32>> {
        self.vector().await
    }

    async fn embed_question(&self, _: &str) -> Result<Vec<f32>> {
        self.vector().await
    }

    fn min_note_score(&self) -> f32 {
        0.0
    }
}

async fn a_change_of_the_model_waits_for_what_uses_the_old_one(database: &TestDatabase) {
    let old = database.open("old").await;
    let (_, access) = user_with_workspace(&old, "Ada").await;
    old.save(&access, RecordId::generate(), note("Blue paint")).await.unwrap();

    let (waiting, may_continue) = (Arc::new(Semaphore::new(0)), Arc::new(Semaphore::new(0)));
    let paused = Paused { waiting: waiting.clone(), may_continue: may_continue.clone() };
    let changing = database.open_with(SameForAll { model: "new" }, vec![Box::new(paused)]).await;

    let search = found_by_meaning(&changing, &access);
    let save = changing.save(&access, RecordId::generate(), note("Red paint"));
    let change = async {
        waiting.acquire_many(2).await.unwrap().forget();
        let mut change = pin!(changing.refresh_embeddings());
        assert!(timeout(StdDuration::from_millis(300), &mut change).await.is_err());
        may_continue.add_permits(2);
        change.await.unwrap()
    };
    let (found, saved, refreshed) = tokio::join!(search, save, change);
    saved.unwrap();
    assert!(found >= 1);
    assert_eq!(refreshed, 2);
    assert_eq!(found_by_meaning(&changing, &access).await, 2);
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
    let counts = tesseract.item_counts(&access).await.unwrap();
    let house = tesseract.place_named(&access, &path(&["House"])).await.unwrap();
    let expected = [(house, 2), (cellar, 2), (shelf, 2), (garage, 1)];
    assert_eq!(counts, HashMap::from(expected));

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

async fn similar_items_come_from_every_workspace(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (user, personal) = user_with_workspace(&tesseract, "Ada").await;
    let family = add_workspace(&tesseract, &user, "Family").await;
    let (_, ben) = user_with_workspace(&tesseract, "Ben").await;
    let save =
        async |access, draft| tesseract.save(access, RecordId::generate(), draft).await.unwrap();
    let all = tesseract.open_workspaces(&user).await.unwrap();
    save(&personal, note("The long ladder belongs to Tom")).await;
    assert!(tesseract.similar_items(&all, "Long ladder", 3).await.unwrap().is_empty());

    let ladders = tesseract.place_named(&personal, &path(&["Long ladder room"])).await.unwrap();
    let brush = save(&personal, item("Paint brush", &[(1, Some(ladders))])).await;
    let used_up = save(&family, item("Ladder", &[(0, None)])).await;
    save(&ben, item("Long ladder", &[(1, None)])).await;
    let hits = tesseract.similar_items(&all, "Long ladder", 3).await.unwrap();
    assert_eq!(Vec::from_iter(hits.into_iter().map(|hit| hit.record)), [used_up, brush]);
}

async fn similar_notes_leave_out_items(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (user, personal) = user_with_workspace(&tesseract, "Ada").await;
    let family = add_workspace(&tesseract, &user, "Family").await;
    let save =
        async |access, draft| tesseract.save(access, RecordId::generate(), draft).await.unwrap();
    let all = tesseract.open_workspaces(&user).await.unwrap();
    let bins = save(&personal, note("Bins go out on Monday")).await;
    let ladder = save(&family, note("Tom lent me his ladder")).await;
    save(&family, item("Ladder", &[(1, None)])).await;

    let hits = tesseract.similar_notes(&all, "Gave the ladder back", 3).await.unwrap();
    assert_eq!(Vec::from_iter(hits.into_iter().map(|hit| hit.record)), [ladder, bins]);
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

async fn an_item_is_found_by_the_code_in_its_photos(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (user, personal) = user_with_workspace(&tesseract, "Ada").await;
    let family = add_workspace(&tesseract, &user, "Family").await;
    let front = upload_file(&tesseract, &personal, LABEL).await;
    let back = upload_file(&tesseract, &personal, LABEL).await;
    let drill = Draft { photos: vec![front, back], ..item("Drill", &[(1, None)]) };
    let drill = tesseract.save(&personal, RecordId::generate(), drill).await.unwrap().id;
    let bill = tesseract.save(&personal, RecordId::generate(), note("Bill 4711 for Ada")).await;
    let bill = bill.unwrap().id;
    assert_eq!(best(&tesseract, &personal, "4711ab").await.id, bill);

    assert_eq!(tesseract.read_photos().await.unwrap(), 2);
    assert_eq!(tesseract.read_photos().await.unwrap(), 0);
    for question in ["SN-4711-AB1234", "what is sn 4711 ab1234?", "ab-1234", "4711"] {
        assert_eq!(best(&tesseract, &personal, question).await.id, drill, "{question}");
    }
    assert_eq!(best(&tesseract, &personal, "bill 4711").await.id, bill);

    tesseract.move_record(&personal, &family, drill).await.unwrap();
    let read = async |access: &WorkspaceAccess| {
        let mut codes = tesseract.codes(slice::from_ref(access), &[drill]).await.unwrap();
        codes.remove(&drill).unwrap_or_default()
    };
    assert_eq!(read(&personal).await, []);
    let codes = read(&family).await;
    let texts = Vec::from_iter(codes.iter().map(|code| (&*code.format, &*code.text)));
    assert_eq!(texts, [("Code 128", "SN-4711-AB1234"), ("Serial number", "0815-XY")]);
    // Easily confused with zeros.
    assert_eq!(best(&tesseract, &family, "O815-XY").await.id, drill);
    let code = &codes[0];

    let elsewhere = tesseract.remove_code(&personal, drill, code.id).await;
    assert!(matches!(elsewhere, Err(Error::NotFound(_))));
    let other = tesseract.save(&family, RecordId::generate(), note("Bread")).await.unwrap();
    let of_another = tesseract.remove_code(&family, other.id, code.id).await;
    assert!(matches!(of_another, Err(Error::NotFound(_))));
    tesseract.delete(&family, drill).await.unwrap();
    assert_eq!(read(&family).await, []);
    assert_eq!(best(&tesseract, &family, "SN-4711-AB1234").await.id, other.id);
    tesseract.restore(&family, drill).await.unwrap();
    assert_eq!(read(&family).await, codes);
    tesseract.remove_code(&family, drill, code.id).await.unwrap();
    assert_eq!(tesseract.read_photos().await.unwrap(), 0);
    assert_eq!(read(&family).await, codes[1..]);
    assert_eq!(best(&tesseract, &family, "SN-4711-AB1234").await.id, other.id);
}

async fn a_photo_that_cannot_be_read_is_given_up(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;
    let photo = upload(&tesseract, &access).await;
    let storage = database.storage().await;
    for _ in 0..3 {
        assert_eq!(storage.unread_photos(3).await.unwrap(), [photo]);
        storage.count_read_attempt(photo).await.unwrap();
    }
    assert_eq!(tesseract.read_photos().await.unwrap(), 0);
}

async fn a_record_is_found_by_what_its_photos_show(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (user, personal) = user_with_workspace(&tesseract, "Ada").await;
    let family = add_workspace(&tesseract, &user, "Family").await;
    let photos =
        vec![upload(&tesseract, &personal).await, upload_file(&tesseract, &personal, LABEL).await];
    let box_7 = Draft { photos, ..item("Box 7", &[(1, None)]) };
    let box_7 = tesseract.save(&personal, RecordId::generate(), box_7).await.unwrap().id;
    let newest = tesseract.save(&personal, RecordId::generate(), note("Jam")).await.unwrap().id;
    assert_eq!(best(&tesseract, &personal, "striped").await.id, newest);

    assert_eq!(tesseract.embed_photos().await.unwrap(), 2);
    assert_eq!(tesseract.embed_photos().await.unwrap(), 0);
    assert_eq!(best(&tesseract, &personal, "striped").await.id, box_7);
    assert_eq!(best(&tesseract, &personal, "plain").await.id, newest);

    tesseract.move_record(&personal, &family, box_7).await.unwrap();
    assert_eq!(best(&tesseract, &personal, "striped").await.id, newest);
    let bread = tesseract.save(&family, RecordId::generate(), note("Bread")).await.unwrap().id;
    assert_eq!(best(&tesseract, &family, "striped").await.id, box_7);
    tesseract.delete(&family, box_7).await.unwrap();
    assert_eq!(best(&tesseract, &family, "striped").await.id, bread);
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
    assert_eq!(storage.discard_unused_photos(later).await.unwrap(), [unused]);
    tesseract.delete_for_good(&access, record.id).await.unwrap();
    assert_eq!(storage.discard_unused_photos(later).await.unwrap().len(), 2);
}

async fn deleted_records_can_be_restored(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (user, personal) = user_with_workspace(&tesseract, "Ada").await;
    let family = add_workspace(&tesseract, &user, "Family").await;
    let all = [personal.clone(), family.clone()];
    let shelf = tesseract.place_named(&personal, &path(&["Cellar"])).await.unwrap();
    let photo = upload(&tesseract, &personal).await;
    let jam = Draft { photos: vec![photo], ..item("Jam", &[(3, Some(shelf))]) };
    let jam = tesseract.save(&personal, RecordId::generate(), jam).await.unwrap();
    let bins = tesseract.save(&family, RecordId::generate(), note("Bins")).await.unwrap();

    tesseract.delete(&personal, jam.id).await.unwrap();
    tesseract.delete(&family, bins.id).await.unwrap();
    for gone in [
        tesseract.record(&personal, jam.id).await.map(drop),
        tesseract.update(&personal, jam.id, note("Jam")).await.map(drop),
        tesseract.move_record(&personal, &family, jam.id).await.map(drop),
        tesseract.delete(&personal, jam.id).await,
    ] {
        assert!(matches!(gone, Err(Error::NotFound("record"))));
    }
    assert!(tesseract.search(&all, "jam in the cellar", 10).await.unwrap().is_empty());
    assert!(tesseract.similar_items(&all, "jam", 10).await.unwrap().is_empty());
    assert!(tesseract.recent(&personal, None, None, 10).await.unwrap().is_empty());

    // Nor do they influence the ranking of others.
    let storage = database.storage().await;
    let workspace = personal.workspace().id;
    assert_eq!(storage.count_records(&[workspace]).await.unwrap(), 0);
    assert!(storage.word_matches(&[workspace], &["jam".to_owned()]).await.unwrap().is_empty());
    assert!(storage.records_in_places(workspace, &[shelf]).await.unwrap().is_empty());

    let first = tesseract.trash(&all, None, 1).await.unwrap().remove(0);
    assert_eq!(first.record, bins);
    let second = tesseract.trash(&all, Some(first.position()), 10).await.unwrap();
    assert_eq!((second.len(), &second[0].record), (1, &jam));

    for _ in 0..2 {
        assert_eq!(tesseract.restore(&personal, jam.id).await.unwrap(), jam);
    }
    assert_eq!(best(&tesseract, &personal, "jam").await, jam);
    let kept = tesseract.delete_for_good(&personal, jam.id).await;
    assert!(matches!(kept, Err(Error::NotFound(_))));

    let (ben_user, _) = user_with_workspace(&tesseract, "Ben").await;
    tesseract.share_workspace(&family, &ben_user, Role::Reader).await.unwrap();
    let as_reader = tesseract.open_workspaces(&ben_user).await.unwrap();
    assert!(tesseract.trash(&as_reader, None, 10).await.unwrap().is_empty());
    let as_reader = tesseract.open_workspace(&ben_user, bins.workspace).await.unwrap();
    let restored = tesseract.restore(&as_reader, bins.id).await;
    assert!(matches!(restored, Err(Error::NotAllowed)));
    let deleted = tesseract.delete_for_good(&as_reader, bins.id).await;
    assert!(matches!(deleted, Err(Error::NotAllowed)));
    tesseract.delete_for_good(&family, bins.id).await.unwrap();
    assert!(matches!(tesseract.restore(&family, bins.id).await, Err(Error::NotFound(_))));
}

async fn the_trash_does_not_keep_places(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;
    let [shelf, shed] = [&["Shelf"], &["Shed"]].map(|names| path(names));
    let shelf = tesseract.place_named(&access, &shelf).await.unwrap();
    let shed = tesseract.place_named(&access, &shed).await.unwrap();
    let stock = [(3, Some(shelf)), (1, None), (2, Some(shed))];
    let jam = tesseract.save(&access, RecordId::generate(), item("Jam", &stock)).await.unwrap();

    tesseract.delete(&access, jam.id).await.unwrap();
    tesseract.remove_place(&access, shelf).await.unwrap();
    let restored = tesseract.restore(&access, jam.id).await.unwrap();
    assert_eq!(restored.stock, item("Jam", &[(4, None), (2, Some(shed))]).stock);
    let removed = tesseract.remove_place(&access, shed).await;
    assert!(matches!(removed, Err(Error::PlaceNotEmpty)));
}

async fn old_trash_is_deleted_for_good(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (_, access) = user_with_workspace(&tesseract, "Ada").await;
    let save =
        async |text| tesseract.save(&access, RecordId::generate(), note(text)).await.unwrap();
    let [old, recent, kept] = [save("Old").await, save("Recent").await, save("Kept").await];
    let old = tesseract.update(&access, old.id, note("Older")).await.unwrap();
    let storage = database.storage().await;
    let now = OffsetDateTime::now_utc();
    for (record, age) in [(&old, Duration::days(31)), (&recent, Duration::days(29))] {
        storage.trash_record(record.workspace, record.id, now - age).await.unwrap();
    }

    assert!(matches!(tesseract.versions(&access, old.id).await, Err(Error::NotFound(_))));
    assert_eq!(storage.versions(old.id).await.unwrap().len(), 1);
    assert_eq!(tesseract.delete_expired_trash().await.unwrap(), 1);
    assert!(storage.versions(old.id).await.unwrap().is_empty());
    let trash = tesseract.trash(slice::from_ref(&access), None, 10).await.unwrap();
    assert_eq!(Vec::from_iter(trash.into_iter().map(|trashed| trashed.record)), [recent]);
    assert_eq!(tesseract.recent(&access, None, None, 10).await.unwrap(), [kept]);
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

async fn only_unused_accounts_can_be_withdrawn(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (ada, family) = user_with_workspace(&tesseract, "Ada").await;
    let (ben, bens) = user_with_workspace(&tesseract, "Ben").await;
    let (cleo, _) = user_with_workspace(&tesseract, "Cleo").await;
    let is_administrator = async |user| tesseract.is_administrator(user).await.unwrap();
    assert!(is_administrator(&ada).await && !is_administrator(&ben).await);

    tesseract.save(&bens, RecordId::generate(), note("Saw")).await.unwrap();
    let refused = tesseract.withdraw_invitation(&ben).await;
    assert!(matches!(refused, Err(Error::Invalid(_))));
    assert_eq!(best(&tesseract, &bens, "saw").await.text, "Saw");

    // What others saved in a workspace that they own as well stays.
    tesseract.save(&family, RecordId::generate(), note("Ladder")).await.unwrap();
    tesseract.share_workspace(&family, &cleo, Role::Owner).await.unwrap();
    tesseract.withdraw_invitation(&cleo).await.unwrap();
    assert!(matches!(tesseract.user(cleo.id).await, Err(Error::NotFound(_))));
    assert_eq!(best(&tesseract, &family, "ladder").await.text, "Ladder");
    assert_eq!(tesseract.members(&family).await.unwrap().len(), 1);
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

const EVERYTHING: AppRights = AppRights {
    read_only: false,
    can_change_texts: true,
    can_see_photos: true,
    can_delete_and_restore: true,
    can_move: true,
};

fn only(access: &WorkspaceAccess) -> AppAccess {
    AppAccess::new(access.clone(), Vec::new(), EVERYTHING)
}

/// The names of the workspaces that the token opens, with what it allows in them.
async fn opened(tesseract: &Tesseract, token: &Token) -> Vec<(String, Role)> {
    let access = tesseract.open_with_token(token).await.unwrap();
    access.all().iter().map(|one| (one.workspace().name.clone(), one.role())).collect()
}

async fn an_access_token_opens_the_chosen_workspaces(database: &TestDatabase) {
    let tesseract = database.open("old").await;
    let (ada_user, ada) = user_with_workspace(&tesseract, "Ada").await;
    let (ben_user, ben) = user_with_workspace(&tesseract, "Ben").await;
    let family = add_workspace(&tesseract, &ada_user, "Family").await;
    let id = AccessTokenId::generate();
    let create = async |user, access: AppAccess| {
        tesseract.create_access_token(user, &access, id, "App").await
    };

    let read_only = AppRights { read_only: true, ..EVERYTHING };
    let both = AppAccess::new(ada.clone(), vec![family.clone(), ada.clone()], read_only);
    let (unseen, _) = create(&ada_user, both).await.unwrap();
    let expected = [("Personal".to_owned(), Role::Reader), ("Family".to_owned(), Role::Reader)];
    assert_eq!(opened(&tesseract, &unseen).await, expected);
    let (token, created) = create(&ada_user, only(&ada)).await.unwrap();
    assert!(matches!(tesseract.open_with_token(&unseen).await, Err(Error::NotFound(_))));
    assert_eq!(tesseract.access_tokens(&ada_user).await.unwrap(), [created]);
    assert_eq!(opened(&tesseract, &token).await, [("Personal".to_owned(), Role::Editor)]);
    assert!(tesseract.access_tokens(&ada_user).await.unwrap()[0].last_used_at.is_some());

    let taken = create(&ben_user, only(&ben)).await;
    assert!(matches!(taken, Err(Error::AlreadyExists(_))));
    let deleted = tesseract.delete_access_token(&ben_user, id).await;
    assert!(matches!(deleted, Err(Error::NotFound(_))));

    tesseract.share_workspace(&family, &ben_user, Role::Reader).await.unwrap();
    let shared = tesseract.open_workspace(&ben_user, family.workspace().id).await.unwrap();
    let connect = async |main: &WorkspaceAccess, other: &WorkspaceAccess| {
        let access = AppAccess::new(main.clone(), vec![other.clone()], EVERYTHING);
        let id = AccessTokenId::generate();
        tesseract.create_access_token(&ben_user, &access, id, "App").await.unwrap().0
    };
    let searches_there = connect(&ben, &shared).await;
    let saves_there = connect(&shared, &ben).await;
    let own = ("Personal".to_owned(), Role::Editor);
    let expected = [own.clone(), ("Family".to_owned(), Role::Reader)];
    assert_eq!(opened(&tesseract, &searches_there).await, expected);
    tesseract.remove_member(&family, &ben_user).await.unwrap();
    assert_eq!(opened(&tesseract, &searches_there).await, [own]);
    let ended = tesseract.open_with_token(&saves_there).await;
    assert!(matches!(ended, Err(Error::NotFound(_))));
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
    let first = tesseract.connect_app(&user, &only(&access), APP, "App").await.unwrap();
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
    let first = tesseract.connect_app(&user, &only(&access), APP, "App").await.unwrap();
    pass_time(database, &user, &first, Duration::hours(1)).await;
    assert!(matches!(tesseract.open_with_token(&first.access).await, Err(Error::NotFound(_))));
    let second = tesseract.refresh_app(APP, &first.refresh).await.unwrap();
    pass_time(database, &user, &second, Duration::days(91)).await;
    let refused = tesseract.refresh_app(APP, &second.refresh).await;
    assert!(matches!(refused, Err(Error::NotFound(_))));
}
