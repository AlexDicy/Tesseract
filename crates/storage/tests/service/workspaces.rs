use std::slice;

use tesseract_core::{Draft, Error, PhotoSize, RecordId, Role, Stock};
use tesseract_testing::{TestDatabase, test_on_each_database};

use crate::{add_workspace, best, item, note, path, upload, user_with_workspace};

test_on_each_database!(
    workspaces_are_separate,
    a_search_ranks_several_workspaces_together,
    a_record_moves_with_its_photos_and_places,
    roles_limit_what_a_member_can_do,
);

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
