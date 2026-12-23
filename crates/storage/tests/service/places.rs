use std::collections::HashMap;

use tesseract_core::{Error, Location, Place, PlaceId, Places, RecordId};
use tesseract_testing::{TestDatabase, test_on_each_database};

use crate::{add_workspace, best, item, note, path, user_with_workspace};

test_on_each_database!(
    items_are_found_by_their_place,
    similar_items_come_from_every_workspace,
    a_place_keeps_its_contents,
    places_are_found_or_added_by_name,
);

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
