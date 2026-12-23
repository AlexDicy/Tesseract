use std::slice;

use tesseract_core::{Draft, Error, RecordId, Role};
use tesseract_testing::{TestDatabase, test_on_each_database};
use time::{Duration, OffsetDateTime};

use crate::{add_workspace, best, item, note, path, upload, user_with_workspace};

test_on_each_database!(
    deleted_records_can_be_restored,
    the_trash_does_not_keep_places,
    old_trash_is_deleted_for_good,
);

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
