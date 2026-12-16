//! Not from C#: `UsdbService` has no tests there.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use uk_store::documents::{Document, UsdbDocument};
use uk_usdb::{UsdbEvent, UsdbService, UsdbStatus, UsdbTextStore};

use crate::fake_client::FakeClient;
use crate::{Data, entry};

struct World {
    data: Data,
    client: FakeClient,
    texts: Arc<UsdbTextStore>,
    usdb: Arc<UsdbService<FakeClient>>,
    events: Arc<Mutex<Vec<UsdbEvent>>>,
}

impl World {
    fn new(data: Data) -> Self {
        let client = FakeClient::default();
        let texts = Arc::new(data.texts());
        let events: Arc<Mutex<Vec<UsdbEvent>>> = Arc::default();
        let on_event = {
            let events = events.clone();
            Box::new(move |event| events.lock().unwrap().push(event))
        };
        let usdb = UsdbService::new(client.clone(), data.catalog.clone(), data.settings(), texts.clone(), on_event);
        Self { usdb: Arc::new(usdb), data, client, texts, events }
    }

    /// The account is stored and the catalog was fetched once.
    fn with_account(data: Data) -> Self {
        account(true).save(&data.settings()).unwrap();
        Self::new(data)
    }

    fn document(&self) -> UsdbDocument {
        UsdbDocument::load(&self.data.settings())
    }

    /// What happened since the last call, without the many `Changed`.
    fn take_events(&self) -> Vec<UsdbEvent> {
        let events = std::mem::take(&mut *self.events.lock().unwrap());
        events.into_iter().filter(|event| *event != UsdbEvent::Changed).collect()
    }
}

fn account(full_sync_done: bool) -> UsdbDocument {
    UsdbDocument { username: Some("dj".into()), password: Some("pw".into()), full_sync_done }
}

#[tokio::test]
async fn first_connect_stores_the_login_and_fetches_everything() {
    let world = World::new(Data::new());
    world.client.usdb().pages = vec![vec![entry(1, 10), entry(2, 20)], vec![entry(3, 5)]];
    assert!(!world.usdb.has_credentials());

    assert!(world.usdb.connect("dj", "pw").await.unwrap());

    assert_eq!(vec!["login dj", "all"], world.client.take_asked());
    assert_eq!(account(true), world.document());
    assert_eq!(UsdbStatus::Synced { songs: 3, updated: None }, world.usdb.status());
    assert_eq!((3, Some("dj".into())), (world.usdb.catalog_count(), world.usdb.username()));
    assert_eq!(vec![UsdbEvent::Online(true), UsdbEvent::CatalogChanged], world.take_events());

    // From now on only what changed.
    world.client.usdb().updated = vec![entry(1, 30)];
    world.usdb.sync(false).await;
    assert_eq!(vec!["updated 20"], world.client.take_asked());
    assert_eq!(UsdbStatus::Synced { songs: 3, updated: Some(1) }, world.usdb.status());
    assert_eq!(30, world.data.catalog.watermark().unwrap().last_mtime);
}

#[tokio::test]
async fn rejected_login_is_not_stored() {
    let world = World::new(Data::new());
    world.client.usdb().rejects_login = true;

    assert!(!world.usdb.connect("dj", "wrong").await.unwrap());

    assert_eq!(UsdbDocument::default(), world.document());
    assert_eq!(UsdbStatus::LoginRejected, world.usdb.status());
    assert_eq!(Vec::<UsdbEvent>::new(), world.take_events());
}

#[tokio::test]
async fn app_connects_by_itself_with_the_stored_login() {
    let world = World::with_account(Data::with(&[entry(1, 10)]));

    world.usdb.internet_changed(true).await;

    assert_eq!(vec!["login dj", "updated 10"], world.client.take_asked());
    assert!(world.usdb.is_connected());

    let nobody = World::new(Data::new());
    nobody.usdb.auto_connect().await;
    assert_eq!(Vec::<String>::new(), nobody.client.take_asked());
}

#[tokio::test]
async fn internet_that_goes_greys_the_songs_and_back_they_are_usable() {
    let world = World::with_account(Data::new());
    world.usdb.internet_changed(true).await;
    world.take_events();
    world.client.take_asked();

    world.usdb.internet_changed(false).await;
    assert_eq!((vec![UsdbEvent::Online(false)], UsdbStatus::NoInternet), (world.take_events(), world.usdb.status()));

    // The session still holds: no new login.
    world.usdb.internet_changed(true).await;
    assert_eq!(vec![UsdbEvent::Online(true)], world.take_events());
    assert_eq!(UsdbStatus::Connected { username: "dj".into() }, world.usdb.status());
    assert_eq!(Vec::<String>::new(), world.client.take_asked());
}

#[tokio::test]
async fn unreachable_usdb_is_told_only_when_the_internet_works() {
    let world = World::with_account(Data::new());
    world.client.usdb().unreachable = true;

    world.usdb.auto_connect().await;
    assert_eq!(Vec::<UsdbEvent>::new(), world.take_events());
    assert_eq!(UsdbStatus::Offline { error: "no route".into() }, world.usdb.status());

    world.usdb.internet_changed(true).await;
    assert_eq!(vec![UsdbEvent::Unreachable { error: "no route".into() }], world.take_events());

    world.usdb.internet_changed(false).await;
    world.client.take_asked();
    world.usdb.auto_connect().await;
    assert_eq!(Vec::<String>::new(), world.client.take_asked());
}

#[tokio::test]
async fn stopped_full_sync_keeps_what_it_has_and_starts_over() {
    let world = World::new(Data::new());
    {
        let mut usdb = world.client.usdb();
        usdb.pages = vec![vec![entry(1, 10)], vec![entry(2, 20)]];
        usdb.stuck_at = Some(1);
    }
    let usdb = world.usdb.clone();
    let connecting = tokio::spawn(async move { usdb.connect("dj", "pw").await.unwrap() });
    while world.usdb.status() != (UsdbStatus::Downloading { songs: 1 }) {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    assert!(world.usdb.is_syncing());
    // A second one does nothing.
    world.usdb.sync(true).await;

    world.usdb.abort_sync();

    assert!(connecting.await.unwrap());
    assert!(!world.usdb.is_syncing());
    assert_eq!(UsdbStatus::Stopped { songs: 1, full: true }, world.usdb.status());
    assert_eq!(account(false), world.document());
    assert_eq!(vec![UsdbEvent::Online(true), UsdbEvent::CatalogChanged], world.take_events());
    world.client.take_asked();

    world.client.usdb().stuck_at = None;
    world.usdb.connect("dj", "pw").await.unwrap();
    assert_eq!(vec!["login dj", "all"], world.client.take_asked());
    assert_eq!((2, account(true)), (world.usdb.catalog_count(), world.document()));
}

#[tokio::test]
async fn dropped_sync_is_over() {
    let world = World::new(Data::new());
    {
        let mut usdb = world.client.usdb();
        usdb.pages = vec![vec![entry(1, 10)]];
        usdb.stuck_at = Some(0);
        usdb.logged_in = true;
    }

    assert!(tokio::time::timeout(Duration::from_millis(20), world.usdb.sync(true)).await.is_err());

    assert!(!world.usdb.is_syncing());
}

#[tokio::test]
async fn failed_sync_says_why() {
    let world = World::with_account(Data::with(&[entry(1, 10)]));
    world.usdb.internet_changed(true).await;
    world.client.usdb().unreachable = true;

    world.usdb.sync(true).await;

    assert_eq!(UsdbStatus::SyncFailed { error: "no route".into() }, world.usdb.status());
    assert_eq!(1, world.usdb.catalog_count());
}

#[tokio::test]
async fn disconnect_forgets_the_account_and_the_catalog_but_no_texts() {
    let world = World::new(Data::new());
    {
        let mut usdb = world.client.usdb();
        usdb.pages = vec![vec![entry(1, 10)], vec![entry(2, 20)]];
        usdb.stuck_at = Some(1);
    }
    world.texts.write(1, "text").unwrap();
    let usdb = world.usdb.clone();
    let connecting = tokio::spawn(async move { usdb.connect("dj", "pw").await });
    while world.usdb.catalog_count() == 0 {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }

    // In the middle of a sync.
    world.usdb.disconnect().await;

    connecting.await.unwrap().unwrap();
    assert_eq!(0, world.usdb.catalog_count());
    assert_eq!((UsdbDocument::default(), false), (world.document(), world.usdb.is_connected()));
    assert_eq!(UsdbStatus::Disconnected, world.usdb.status());
    assert_eq!(1, world.texts.count());
}

#[tokio::test]
async fn text_comes_from_usdb_once_and_then_from_disk() {
    let world = World::with_account(Data::with(&[entry(7, 100)]));
    world.client.usdb().texts.insert(7, "#TITLE:a".into());

    assert_eq!("#TITLE:a", world.usdb.song_txt(7, Some(100)).await.unwrap());
    // Logged in for it.
    assert_eq!(vec!["login dj", "text 7"], world.client.take_asked());
    assert_eq!(vec![UsdbEvent::Online(true)], world.take_events());

    world.client.usdb().unreachable = true;
    assert_eq!("#TITLE:a", world.usdb.song_txt(7, Some(100)).await.unwrap());
    assert_eq!("#TITLE:a", world.usdb.song_txt(7, None).await.unwrap());
    assert_eq!(Vec::<String>::new(), world.client.take_asked());
}

#[tokio::test]
async fn text_changed_on_usdb_is_fetched_again_if_possible() {
    let in_the_future = Some(i64::from(i32::MAX));
    let world = World::with_account(Data::with(&[entry(7, 100)]));
    world.texts.write(7, "old").unwrap();

    world.client.usdb().unreachable = true;
    assert_eq!("old", world.usdb.song_txt(7, in_the_future).await.unwrap());

    world.client.usdb().unreachable = false;
    world.client.usdb().texts.insert(7, "new".into());
    assert_eq!("new", world.usdb.song_txt(7, in_the_future).await.unwrap());
    world.client.usdb().texts.clear();
    assert_eq!("new", world.usdb.song_txt(7, None).await.unwrap());
}

#[tokio::test]
async fn text_without_an_account_is_an_error() {
    let world = World::new(Data::new());
    let error = world.usdb.song_txt(7, None).await.unwrap_err();
    assert_eq!("Not connected to USDB — connect under Song Sources", error.message);

    let world = World::with_account(Data::new());
    world.client.usdb().rejects_login = true;
    let error = world.usdb.song_txt(7, None).await.unwrap_err();
    assert_eq!("USDB login rejected — check the credentials under Song Sources", error.message);
}
