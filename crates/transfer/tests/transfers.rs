//! Moves everything from one install to another one.

use std::io::{Cursor, Read, Write};
use std::time::Duration;

use sha2::{Digest, Sha256};
use tesseract_core::{
    Checksum, Draft, Error, Location, PhotoId, PhotoSize, Place, PlaceId, Record, RecordId, Role,
    Stock, Tesseract, User, WorkspaceAccess, WorkspaceId,
};
use tesseract_testing::{LABEL, TestDatabase, test_on_each_database};
use tesseract_transfer::{ExportStatus, Import, ImportStatus, Refusal, Transfers};
use tokio::runtime::Runtime;
use tokio::time::sleep;
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

test_on_each_database!(
    everything_arrives_once,
    others_get_their_own_copy,
    a_member_exports_no_more_than_they_can_see,
    a_file_can_contain_anything,
);

async fn new_user(tesseract: &Tesseract, name: &str) -> (User, WorkspaceAccess) {
    let user = tesseract.create_user(name).await.unwrap();
    let access = tesseract.open_workspaces(&user).await.unwrap().remove(0);
    (user, access)
}

fn note(text: &str) -> Draft {
    Draft { text: text.to_owned(), ..Draft::default() }
}

/// A house with a shelf, and a drill on it that has a photo with codes and an earlier version.
async fn save_drill(tesseract: &Tesseract, access: &WorkspaceAccess) -> (Record, PlaceId) {
    let house = Place {
        id: PlaceId::generate(),
        parent: None,
        name: "House".to_owned(),
        location: Some(Location::new(10.0, 20.0).unwrap()),
    };
    let house = tesseract.add_place(access, house).await.unwrap().id;
    let path = ["House".to_owned(), "Shelf".to_owned()];
    let shelf = tesseract.place_named(access, &path).await.unwrap();
    let photo = PhotoId::generate();
    tesseract.start_photo(access, photo).await.unwrap();
    tesseract.receive_photo(access, photo, 0, LABEL.to_vec()).await.unwrap();
    let checksum = Checksum(Sha256::digest(LABEL).into());
    tesseract.finish_photo(access, photo, checksum).await.unwrap();

    let stock = vec![Stock { count: 1, place: Some(shelf) }];
    let drill = Draft { photos: vec![photo], stock, ..note("Drill") };
    let saved = tesseract.save(access, RecordId::generate(), drill.clone()).await.unwrap();
    let stock = vec![Stock { count: 2, place: Some(shelf) }, Stock { count: 1, place: None }];
    let context = Some("Makes holes".to_owned());
    let drill = Draft { context, stock, ..drill };
    (tesseract.update(access, saved.id, drill).await.unwrap(), house)
}

async fn export(transfers: &Transfers, user: &User, workspaces: &[WorkspaceId]) -> Vec<u8> {
    let id = Uuid::now_v7();
    transfers.start_export(user, id, workspaces).await.unwrap();
    while transfers.export(user).unwrap().status == ExportStatus::Preparing {
        sleep(Duration::from_millis(5)).await;
    }
    let (export, mut archive) = transfers.open_export(user, id).await.unwrap();
    let mut file = Vec::new();
    archive.read_to_end(&mut file).unwrap();
    assert_eq!(file.len() as u64, export.size);
    file
}

/// Returns when the user has to do something.
async fn wait(transfers: &Transfers, user: &User) -> Import {
    loop {
        let (import, _) = transfers.import(user).await.unwrap().unwrap();
        if !matches!(import.status, ImportStatus::Checking | ImportStatus::Importing) {
            return import;
        }
        sleep(Duration::from_millis(5)).await;
    }
}

async fn upload(transfers: &Transfers, user: &User, file: &[u8]) -> Import {
    let id = Uuid::now_v7();
    transfers.start_import(user, id, "export.zip", file.len() as u64).await.unwrap();
    for (number, part) in file.chunks(4096).enumerate() {
        let offset = number as u64 * 4096;
        transfers.receive_import(user, id, offset, part.to_vec()).await.unwrap();
    }
    wait(transfers, user).await
}

/// Imports the only workspace of the file.
async fn import(
    transfers: &Transfers,
    user: &User,
    file: &[u8],
    to: Option<WorkspaceId>,
) -> Import {
    let import = upload(transfers, user, file).await;
    assert_eq!(import.status, ImportStatus::Ready);
    let from = WorkspaceId(import.contents.unwrap().workspaces[0].id);
    transfers.import_into(user, import.id, &[(from, to)]).await.unwrap();
    let import = wait(transfers, user).await;
    assert_eq!(import.status, ImportStatus::Done);
    import
}

async fn everything_arrives_once(database: &TestDatabase) {
    let old_database = TestDatabase::sqlite();
    let old = old_database.open("model").await;
    let (ada, personal) = new_user(&old, "Ada").await;
    let (drill, house) = save_drill(&old, &personal).await;
    old.read_photos().await.unwrap();
    let from_personal = std::slice::from_ref(&personal);
    let codes = old.codes(from_personal, &[drill.id]).await.unwrap().remove(&drill.id).unwrap();
    old.remove_code(&personal, drill.id, codes[0].id).await.unwrap();
    let bins = old.save(&personal, RecordId::generate(), note("Bins")).await.unwrap();
    let deleted = old.save(&personal, RecordId::generate(), note("Old")).await.unwrap();
    old.delete(&personal, deleted.id).await.unwrap();
    let file = export(&old_database.transfers(&old), &ada, &[personal.workspace().id]).await;

    let new = database.open("model").await;
    let (ada, access) = new_user(&new, "Ada").await;
    // It is already there, but without the shelf.
    let own_house = new.place_named(&access, &["house".to_owned()]).await.unwrap();
    let transfers = database.transfers(&new);
    let target = access.workspace().id;
    let imported = import(&transfers, &ada, &file, Some(target)).await;
    assert_eq!((imported.progress.added, imported.progress.known, imported.total()), (2, 0, 2));

    let records = new.recent(&access, None, None, 10).await.unwrap();
    assert_eq!(records[0], Record { workspace: target, ..bins });
    let copy = &records[1];
    assert_eq!((copy.id, &copy.text, &copy.context), (drill.id, &drill.text, &drill.context));
    assert_eq!((copy.created_at, copy.updated_at), (drill.created_at, drill.updated_at));
    let places = new.places(&access).await.unwrap();
    let shelf = drill.stock[0].place.unwrap();
    assert_eq!(copy.stock, drill.stock);
    assert_eq!(places.path(shelf), ["house", "Shelf"]);
    assert!(places.get(house).is_none() && places.get(own_house).is_some());
    let version = &new.versions(&access, drill.id).await.unwrap()[0];
    assert_eq!((version.saved_at, version.stock[0].count), (drill.created_at, 1));
    assert!(!new.read_photo(&access, copy.photos[0], PhotoSize::Small).await.unwrap().is_empty());
    // The code that was removed does not come back.
    assert_eq!(new.read_photos().await.unwrap(), 0);
    let found = new.codes(std::slice::from_ref(&access), &[drill.id]).await.unwrap();
    assert_eq!(Vec::from_iter(found[&drill.id].iter().map(|code| &code.text)), [&codes[1].text]);
    let hits = new.search(std::slice::from_ref(&access), "holes", 1).await.unwrap();
    assert_eq!(hits[0].record, *copy);

    new.change_place(&access, shelf, "Cupboard", None).await.unwrap();
    new.delete(&access, records[0].id).await.unwrap();
    for to in [Some(target), None] {
        let again = import(&transfers, &ada, &file, to).await;
        assert_eq!((again.progress.added, again.progress.known), (0, 2));
    }
    assert_eq!(new.recent(&access, None, None, 10).await.unwrap(), std::slice::from_ref(copy));
    let places = new.places(&access).await.unwrap();
    assert_eq!(places.path(shelf), ["Cupboard"]);
    assert_eq!(places.iter().count(), 2);
}

async fn others_get_their_own_copy(database: &TestDatabase) {
    let tesseract = database.open("model").await;
    let transfers = database.transfers(&tesseract);
    let (ada, hers) = new_user(&tesseract, "Ada").await;
    let (ben, _) = new_user(&tesseract, "Ben").await;
    let (drill, house) = save_drill(&tesseract, &hers).await;
    let file = export(&transfers, &ada, &[hers.workspace().id]).await;

    for expected in [(1, 0), (0, 1)] {
        let import = import(&transfers, &ben, &file, None).await;
        assert_eq!((import.progress.added, import.progress.known), expected);
    }
    let his = tesseract.open_workspaces(&ben).await.unwrap().remove(1);
    assert_eq!(his.workspace().name, hers.workspace().name);
    let copy = tesseract.recent(&his, None, None, 10).await.unwrap().remove(0);
    assert!(copy.id != drill.id && copy.photos != drill.photos);
    let places = tesseract.places(&his).await.unwrap();
    assert_eq!(places.path(copy.stock[0].place.unwrap()), ["House", "Shelf"]);
    assert!(places.get(house).is_none());
    assert_eq!(tesseract.record(&hers, drill.id).await.unwrap(), drill);

    let id = transfers.export(&ada).unwrap().id;
    assert!(matches!(transfers.open_export(&ben, id).await, Err(Error::NotFound(_))));
    let taken = transfers.start_export(&ben, id, &[his.workspace().id]).await;
    assert!(matches!(taken, Err(Error::AlreadyExists(_))));
    let foreign = transfers.start_export(&ben, Uuid::now_v7(), &[hers.workspace().id]).await;
    assert!(matches!(foreign, Err(Error::NotFound(_))));
}

async fn a_member_exports_no_more_than_they_can_see(database: &TestDatabase) {
    let tesseract = database.open("model").await;
    let transfers = database.transfers(&tesseract);
    let (ada, hers) = new_user(&tesseract, "Ada").await;
    let (ben, _) = new_user(&tesseract, "Ben").await;
    save_drill(&tesseract, &hers).await;
    let shared = hers.workspace().id;
    tesseract.share_workspace(&hers, &ben, Role::Editor).await.unwrap();

    let photo = |file: &[u8]| {
        let mut zip = ZipArchive::new(Cursor::new(file.to_vec())).unwrap();
        let mut manifest = String::new();
        zip.by_name("tesseract.json").unwrap().read_to_string(&mut manifest).unwrap();
        let mut photo = Vec::new();
        zip.by_index(3).unwrap().read_to_end(&mut photo).unwrap();
        (manifest.contains("latitude"), photo)
    };
    assert_eq!(photo(&export(&transfers, &ada, &[shared]).await), (true, LABEL.to_vec()));
    let file = export(&transfers, &ben, &[shared]).await;
    let (has_location, his_photo) = photo(&file);
    assert!(!has_location && his_photo.starts_with(b"\xff\xd8"));

    let import = upload(&transfers, &ben, &file).await;
    tesseract.share_workspace(&hers, &ben, Role::Reader).await.unwrap();
    let as_reader = transfers.import_into(&ben, import.id, &[(shared, Some(shared))]).await;
    assert!(matches!(as_reader, Err(Error::NotAllowed)));
    tesseract.remove_member(&hers, &ben).await.unwrap();
    let id = transfers.export(&ben).unwrap().id;
    assert!(matches!(transfers.open_export(&ben, id).await, Err(Error::NotFound(_))));
}

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

async fn a_file_can_contain_anything(database: &TestDatabase) {
    const HOUSE: &str = "01900000-0000-7000-8000-0000000000a1";
    const NOTE: &str = "01900000-0000-7000-8000-0000000000b1";
    const WORKSPACE: &str = "01900000-0000-7000-8000-0000000000c1";
    let tesseract = database.open("model").await;
    let transfers = database.transfers(&tesseract);
    let (ada, access) = new_user(&tesseract, "Ada").await;
    let manifest = |version: u32, places: &str| {
        let workspace = format!(r#"{{"id":"{WORKSPACE}","name":"Home","places":[{places}]}}"#);
        format!(
            r#"{{"format":"tesseract-export","version":{version},
                "exported_at":"2026-12-23T10:00:00Z","workspaces":[{workspace}]}}"#
        )
        .into_bytes()
    };
    let house = format!(r#"{{"id":"{HOUSE}","name":"House"}}"#);
    let house = house.as_str();
    let own_parent = format!(r#"{{"id":"{HOUSE}","name":"House","parent_id":"{HOUSE}"}}"#);
    let large = vec![b' '; 80 << 20];

    let good = zip(&[("tesseract.json", &manifest(1, house)), ("records.jsonl", b"")]);
    let mut damaged = good.clone();
    damaged[60] ^= 1;
    for (file, refusal) in [
        (b"not a ZIP file".to_vec(), Refusal::Unreadable),
        (zip(&[("other.json", b"{}")]), Refusal::Unreadable),
        (damaged, Refusal::Unreadable),
        (good[..good.len() - 1].to_vec(), Refusal::Unreadable),
        (zip(&[("tesseract.json", &manifest(2, "3"))]), Refusal::NewerVersion),
        (zip(&[("tesseract.json", &manifest(1, &own_parent))]), Refusal::Unreadable),
        (
            zip(&[("tesseract.json", &manifest(1, house)), ("records.jsonl", &large)]),
            Refusal::Unreadable,
        ),
    ] {
        let import = upload(&transfers, &ada, &file).await;
        assert_eq!(import.status, ImportStatus::Refused(refusal));
    }

    let record = |id: &str, more: &str| {
        format!(
            r#"{{"id":"{id}","workspace_id":"{WORKSPACE}","created_at":"2026-12-23T10:00:00+02:00",
                "updated_at":"9999-12-23T10:00:00Z",{more}}}"#
        )
        .replace('\n', "")
    };
    let id = |last: u32| format!("01900000-0000-7000-8000-0000000001{last:02}");
    let photo = |file: &str| format!(r#"[{{"id":"{HOUSE}","file":"{file}"}}]"#);
    let wifi = r#"[{"format":"QR Code","text":"WIFI:S:Home;P:invented;;"}]"#;
    let photos = format!(
        r#"[{{"id":"{HOUSE}","file":"a.png","codes":{wifi}}},
            {{"id":"{NOTE}","file":"b"}},{{"id":"{WORKSPACE}","file":"gone"}}]"#
    );
    let key = ["-----BEGIN ", "PRIVATE KEY-----"].concat();
    let lines = [
        record(NOTE, &format!(r#""text":" Hammer ","photos":{photos}"#)),
        String::new(),
        record(NOTE, r#""text":"Same id""#),
        record(&id(1), r#""text":"""#),
        record(&id(2), &format!(r#""text":"{key}""#)),
        record(
            &id(3),
            &format!(r#""text":"Saw","stock":[{{"count":1,"place":{{"id":"{NOTE}"}}}}]"#),
        ),
        record(&id(4), &format!(r#""text":"Saw","photos":{}"#, photo("a.png"))),
        record(
            &id(5),
            r#""text":"Saw","versions":[{"text":"","saved_at":"2026-12-23T10:00:00Z"}]"#,
        ),
        record(&id(6), r#""text":"Saw""#).replace(WORKSPACE, HOUSE),
        "[]".to_owned(),
    ];
    let file = zip(&[
        ("records.jsonl", lines.join("\n").as_bytes()),
        ("tesseract.json", &manifest(1, house)),
        ("a.png", LABEL),
        ("b", b"not a photo"),
    ]);
    let import = import(&transfers, &ada, &file, Some(access.workspace().id)).await;
    let contents = import.contents.unwrap();
    assert_eq!((contents.workspaces[0].records, contents.missing_photos), (1, 1));
    assert_eq!(contents.refused_records, 8);
    let lines = Vec::from_iter(contents.problems.iter().map(|problem| problem.line));
    assert_eq!(lines, Vec::from_iter(3..=10));
    assert_eq!((import.progress.added, import.progress.refused_photos), (1, 1));

    let records = tesseract.recent(&access, None, None, 10).await.unwrap();
    let [hammer] = &records[..] else { panic!("{records:?}") };
    assert_eq!((hammer.text.as_str(), hammer.photos.len()), ("Hammer", 1));
    assert_eq!(hammer.created_at.to_string(), "2026-12-23 8:00:00.0 +00:00:00");
    assert!(hammer.updated_at.year() < 9999);
    assert!(tesseract.codes(&[access], &[hammer.id]).await.unwrap().is_empty());
}

#[test]
fn continues_after_a_restart() {
    const COUNT: u64 = 150;
    let database = TestDatabase::sqlite();
    let (ada, file, target) = Runtime::new().unwrap().block_on(async {
        let old_database = TestDatabase::sqlite();
        let old = old_database.open("model").await;
        let (ada, access) = new_user(&old, "Ada").await;
        for number in 0..COUNT {
            old.save(&access, RecordId::generate(), note(&number.to_string())).await.unwrap();
        }
        let file = export(&old_database.transfers(&old), &ada, &[access.workspace().id]).await;
        let new = database.open("model").await;
        let (ada, access) = new_user(&new, "Ada").await;
        (ada, file, access.workspace().id)
    });

    let (first, second) = file.split_at(1000);
    let id = Uuid::now_v7();
    let size = file.len() as u64;
    Runtime::new().unwrap().block_on(async {
        let transfers = database.transfers(&database.open("model").await);
        transfers.start_import(&ada, id, "export.zip", size).await.unwrap();
        transfers.receive_import(&ada, id, 0, first.to_vec()).await.unwrap();
    });
    let runtime = Runtime::new().unwrap();
    runtime.block_on(async {
        let transfers = database.transfers(&database.open("model").await);
        transfers.resume();
        let (_, received) = transfers.start_import(&ada, id, "export.zip", size).await.unwrap();
        assert_eq!(received, 1000);
        // The answer got lost, so the part comes again.
        assert_eq!(transfers.receive_import(&ada, id, 0, first.to_vec()).await.unwrap(), 1000);
        transfers.receive_import(&ada, id, 1000, second.to_vec()).await.unwrap();
        let contents = wait(&transfers, &ada).await.contents.unwrap();
        let from = WorkspaceId(contents.workspaces[0].id);
        transfers.import_into(&ada, id, &[(from, Some(target))]).await.unwrap();
        while transfers.import(&ada).await.unwrap().unwrap().0.progress.added == 0 {
            sleep(Duration::from_millis(1)).await;
        }
    });
    runtime.shutdown_background();

    Runtime::new().unwrap().block_on(async {
        let tesseract = database.open("model").await;
        let transfers = database.transfers(&tesseract);
        assert_eq!(
            transfers.import(&ada).await.unwrap().unwrap().0.status,
            ImportStatus::Importing
        );
        transfers.resume();
        let import = wait(&transfers, &ada).await;
        assert_eq!(import.status, ImportStatus::Done);
        assert_eq!(import.progress.added + import.progress.known, COUNT);
        let access = tesseract.open_workspace(&ada, target).await.unwrap();
        let records = tesseract.recent(&access, None, None, 1000).await.unwrap();
        assert_eq!(records.len() as u64, COUNT);
    });
}
