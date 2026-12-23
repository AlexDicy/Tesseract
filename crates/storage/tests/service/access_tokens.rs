use sha2::{Digest, Sha256};
use tesseract_core::{
    AccessTokenId, AppAccess, AppRights, AppTokens, Error, Role, Tesseract, Token, TokenHash, User,
    WorkspaceAccess,
};
use tesseract_testing::{TestDatabase, test_on_each_database};
use time::Duration;

use crate::{add_workspace, user_with_workspace};

test_on_each_database!(
    an_access_token_opens_the_chosen_workspaces,
    an_app_can_repeat_a_refresh_until_it_has_the_answer,
    an_app_that_stops_refreshing_loses_access,
);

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
