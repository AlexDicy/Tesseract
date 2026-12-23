use std::slice;

use tesseract_core::{Draft, Error, PhotoId, PhotoSize, RecordId, WorkspaceAccess};
use tesseract_testing::{LABEL, TestDatabase, test_on_each_database};
use time::{Duration, OffsetDateTime};

use crate::{add_workspace, best, item, note, upload, upload_file, user_with_workspace};

test_on_each_database!(
    a_photo_belongs_to_one_record,
    an_item_is_found_by_the_code_in_its_photos,
    a_photo_that_cannot_be_read_is_given_up,
    a_record_is_found_by_what_its_photos_show,
    unused_photos_are_deleted,
);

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
