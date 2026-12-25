//! The list over a real session, the real client and an in-memory store.

use std::sync::{Arc, Condvar, Mutex, PoisonError, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use gatuno_browse::application::Screen;
use gatuno_browse::domain::{
    ActiveFilter, Columns, FilterEdit, Launch, LaunchFocus, LayoutMode, Load, More, Opening, Pick,
    Sort,
};
use gatuno_content::BookType;
use gatuno_core::ServerAddress;
use gatuno_session::{
    Cookies, Owner, Secret, SecretId, SecretStore, SecretStoreError, SessionError,
};
use gatuno_testkit::{FakeSecretStore, HttpMock, RefusedPort};

use crate::common::{USER_A, USER_B, titles};
use crate::rig::{Kept, Rig, holds, per_user, ready, real, two_pages, until};

#[test]
fn a_sign_in_a_switch_of_user_and_a_sign_out_each_load_the_list_of_the_new_scope() {
    real(async {
        let api = per_user(Duration::ZERO).await;
        let rig = Rig::on(&api.uri());
        let screen = rig.browse.open(Opening::default());
        assert_eq!(ready(&screen).await, ["Of everyone"]);
        rig.sign_in(USER_A, &[]);
        holds(&screen, "Of A").await;
        rig.sign_in(USER_B, &[]);
        holds(&screen, "Of B").await;
        rig.sign_out();
        holds(&screen, "Of everyone").await;
    });
}

/// Waits until the server got `count` requests for the list.
async fn asked(api: &HttpMock, count: usize) {
    let arrived = async {
        while api.request_count("/books").await < count {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let waited = tokio::time::timeout(Duration::from_secs(10), arrived).await;
    waited.expect("the request comes");
}

#[test]
fn a_sign_out_during_a_request_ends_with_the_list_of_the_guest_only() {
    real(async {
        let api = per_user(Duration::from_millis(300)).await;
        let rig = Rig::on(&api.uri());
        rig.sign_in(USER_A, &[]);
        let screen = rig.browse.open(Opening::default());
        asked(&api, 1).await;
        rig.sign_out();
        // The first books the screen ever shows are the guest's.
        let state = until(&screen, |state| !state.books.is_empty()).await;
        assert_eq!(titles(&state), ["Of everyone"]);
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert_eq!(titles(&screen.state()), ["Of everyone"]);
    });
}

#[test]
fn the_pages_come_from_the_server_and_offline_from_the_store() {
    real(async {
        let api = two_pages().await;
        let kept = Kept::new();
        let online = Rig::over(&api.uri(), &kept, Arc::new(FakeSecretStore::new()));
        let screen = online.browse.open(Opening::default());
        assert_eq!(ready(&screen).await, ["One"]);
        assert_eq!(screen.state().load, Load::Ready(More::Available));
        screen.load_more();
        let both = until(&screen, |state| state.books.len() == 2).await;
        assert_eq!(titles(&both), ["One", "Two"]);
        assert_eq!(both.load, Load::Ready(More::Exhausted));
        let port = RefusedPort::bind().expect("port");
        let offline = Rig::over(&port.uri(), &kept, Arc::new(FakeSecretStore::new()));
        let screen = offline.browse.open(Opening::default());
        let mut saved = ready(&screen).await;
        saved.sort();
        assert_eq!(saved, ["One", "Two"]);
    });
}

/// A secret store whose writes wait while it is shut, as a slow Keystore does.
#[derive(Debug, Default)]
struct SlowStore {
    inner: FakeSecretStore,
    shut: Mutex<bool>,
    moved: Condvar,
    waiting: Mutex<Option<mpsc::Sender<()>>>,
}

impl SlowStore {
    /// Shuts the store; the receiver is told when a write waits.
    fn shut(&self) -> mpsc::Receiver<()> {
        let (told, waiting) = mpsc::channel();
        *self.waiting.lock().unwrap_or_else(PoisonError::into_inner) = Some(told);
        *self.shut.lock().unwrap_or_else(PoisonError::into_inner) = true;
        waiting
    }

    fn release(&self) {
        *self.shut.lock().unwrap_or_else(PoisonError::into_inner) = false;
        self.moved.notify_all();
    }

    fn pass(&self) {
        let told = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        // Nobody listens any more once the test has seen the first write.
        told.iter().for_each(|told| told.send(()).unwrap_or(()));
        drop(told);
        let open = self.moved.wait_while(
            self.shut.lock().unwrap_or_else(PoisonError::into_inner),
            |shut| *shut,
        );
        drop(open.unwrap_or_else(PoisonError::into_inner));
    }
}

impl SecretStore for SlowStore {
    fn read(&self, address: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        self.inner.read(address)
    }

    fn write(&self, address: &SecretId, value: &Secret) -> Result<(), SecretStoreError> {
        self.pass();
        self.inner.write(address, value)
    }

    fn delete(&self, address: &SecretId) -> Result<(), SecretStoreError> {
        self.inner.delete(address)
    }

    fn clear_owner(&self, owner: Owner) -> Result<(), SecretStoreError> {
        self.inner.clear_owner(owner)
    }
}

/// The commands of #577.
fn filter_commands(screen: &Screen) {
    screen.open_filters();
    // Lets the loads of the lists reach their read of the scope too.
    std::thread::sleep(Duration::from_millis(50));
    screen.edit_filter(&FilterEdit::Year(Some(1988)));
    screen.clear_filters();
    screen.cancel_filters();
    screen.open_filters();
    screen.edit_filter(&FilterEdit::Type(BookType::Manga, Pick::Chosen));
    screen.apply_filters();
    screen.remove_filter(&ActiveFilter::Type(BookType::Manga));
    screen.retry_options();
    screen.set_layout(LayoutMode::List);
    screen.set_columns(Columns::new(3));
    screen.launch(Launch {
        nonce: 1,
        focus: Some(LaunchFocus::Search),
        sort: Some(Sort::TitleDescending),
    });
    screen.focus_taken(1);
}

/// Opens a screen and sends it every command, as the main thread does.
fn main_thread(rig: &Rig) {
    let screen = rig.browse.open(Opening::default());
    // Lets the load reach its read of the scope, which does wait.
    std::thread::sleep(Duration::from_millis(50));
    screen.search("a");
    screen.sort(Sort::TitleAscending);
    screen.refresh();
    screen.load_more();
    screen.retry();
    filter_commands(&screen);
    assert_eq!(screen.state().load, Load::Loading);
    screen.close();
}

/// Stores a cookie jar of `server` on another thread.
fn slow_write(rig: &Rig, server: &str) -> JoinHandle<Result<(), SessionError>> {
    let session = Arc::clone(&rig.session);
    let address = ServerAddress::new(server).expect("address");
    let jar = Cookies::new(address.origin().clone(), Secret::new(b"jar".to_vec()));
    std::thread::spawn(move || session.store_cookies(jar))
}

#[test]
fn no_command_waits_for_a_write_to_the_secret_store() {
    real(async {
        let store = Arc::new(SlowStore::default());
        let secrets: Arc<dyn SecretStore> = store.clone();
        let port = RefusedPort::bind().expect("port");
        let rig = Arc::new(Rig::over(&port.uri(), &Kept::new(), secrets));
        let writing = store.shut();
        let write = slow_write(&rig, &port.uri());
        let soon = Duration::from_secs(10);
        writing.recv_timeout(soon).expect("the write waits");
        let (done, finished) = mpsc::channel();
        let shared = Arc::clone(&rig);
        let runtime = tokio::runtime::Handle::current();
        let commands = std::thread::spawn(move || {
            let _entered = runtime.enter();
            main_thread(&shared);
            done.send(()).expect("told");
        });
        let returned = finished.recv_timeout(soon);
        // Released before the check, so a failure does not hang the test.
        store.release();
        commands.join().expect("commands");
        write.join().expect("write").expect("stored");
        assert_eq!(returned, Ok(()), "a command waited for the store");
    });
}
