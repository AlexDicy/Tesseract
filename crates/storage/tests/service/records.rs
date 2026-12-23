use std::slice;

use tesseract_core::{Draft, Error, RecordId, Version};
use tesseract_testing::{TestDatabase, test_on_each_database};

use crate::{add_workspace, best, item, note, path, upload, user_with_workspace};

test_on_each_database!(
    words_follow_every_change,
    earlier_versions_can_be_restored,
    a_restored_item_returns_to_its_places,
    changes_at_the_same_time_are_all_kept,
    a_repeated_save_changes_nothing,
    refuses_what_it_should_not_store,
    lists_records_page_by_page,
    similar_notes_leave_out_items,
);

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
