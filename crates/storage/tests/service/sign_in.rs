use tesseract_core::{Error, RecordId, Role, SignInMethod, Token, TokenHash};
use tesseract_testing::{TestDatabase, test_on_each_database};
use time::Duration;

use crate::{best, note, user_with_workspace};

test_on_each_database!(
    an_invitation_works_once_until_it_expires,
    only_unused_accounts_can_be_withdrawn,
    sessions_end_with_their_way_to_sign_in,
);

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
