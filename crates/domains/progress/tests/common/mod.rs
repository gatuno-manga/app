//! What the tests of the crate share: the progress object over the in-memory store.

use std::ops::Deref;
use std::sync::{Arc, Mutex};

use gatuno_content::ChapterKind;
use gatuno_core::{BookId, ChapterId, Generation, RequestScope, UserId};
use gatuno_progress::{
    ChapterRef, Progress, Save, Scope, ScopeSource, StoredProgress, Target, UserKey,
};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::in_memory_store;

/// A first user.
pub const ADA: &str = "123e4567-e89b-12d3-a456-4266141740a1";
/// A second user.
pub const BOB: &str = "123e4567-e89b-12d3-a456-4266141740b2";

/// The id of a book of the fixtures, from its number.
///
/// # Panics
/// Never: the text is a UUID.
#[must_use]
pub fn book(number: u32) -> BookId {
    BookId::new(&format!("123e4567-e89b-12d3-a456-4266141741{number:02}")).expect("id")
}

/// The id of a chapter of the fixtures, from its number.
///
/// # Panics
/// Never: the text is a UUID.
#[must_use]
pub fn chapter(number: u32) -> ChapterId {
    ChapterId::new(&format!("123e4567-e89b-12d3-a456-4266141742{number:02}")).expect("id")
}

/// The key of a signed-in user.
///
/// # Panics
/// Never: the ids are constants.
#[must_use]
pub fn user(text: &str) -> UserKey {
    UserKey::User(UserId::new(text).expect("id"))
}

/// A source of the session's scope a test sets by hand.
#[derive(Debug)]
struct Switch(Mutex<Scope>);

impl ScopeSource for Switch {
    fn current(&self) -> Scope {
        self.0.lock().expect("lock").clone()
    }
}

/// The scope of a user at a generation.
#[must_use]
pub fn scope_at(generation: u64, user: &UserKey) -> Scope {
    let account = match user {
        UserKey::Guest => None,
        UserKey::User(account) => Some(account.clone()),
    };
    Scope::new(&RequestScope::new(Generation::new(generation), account))
}

/// The progress object over a fresh in-memory store, with the session's scope set by hand.
#[derive(Debug)]
pub struct Fixture {
    progress: Progress,
    database: Arc<Database>,
    switch: Arc<Switch>,
}

impl Fixture {
    /// The scope of `user` at generation 0, made the session's.
    ///
    /// # Panics
    /// Never: the lock is not poisoned.
    #[must_use]
    pub fn as_user(&self, user: &UserKey) -> Scope {
        let scope = scope_at(0, user);
        *self.switch.0.lock().expect("lock") = scope.clone();
        scope
    }

    /// The server takes every mark that waits, as the sync writes it (#487).
    ///
    /// # Panics
    /// When the store fails.
    pub fn sent(&self) {
        let connection = self.database.connection();
        let sent = connection.execute("UPDATE progress_read_marks SET sync_state = 'synced'", []);
        drop(connection);
        sent.expect("sent");
    }

    /// Says when the row of a chapter was read, as if its save had been made then.
    ///
    /// # Panics
    /// When the store fails.
    pub fn read_at(&self, (user, number): (&UserKey, u32), millis: i64) {
        let sql =
            "UPDATE progress_entries SET read_at = ?1 WHERE user_key = ?2 AND chapter_id = ?3";
        let (user, chapter) = (user.as_text(), chapter(number));
        let connection = self.database.connection();
        let changed = connection.execute(sql, (millis, user, chapter.as_str()));
        drop(connection);
        assert_eq!(changed.expect("read at"), 1);
    }

    /// Makes `scope` the session's.
    ///
    /// # Panics
    /// Never: the lock is not poisoned.
    pub fn set(&self, scope: &Scope) {
        *self.switch.0.lock().expect("lock") = scope.clone();
    }
}

impl Deref for Fixture {
    type Target = Progress;

    fn deref(&self) -> &Progress {
        &self.progress
    }
}

/// The progress object over a fresh in-memory store.
///
/// # Panics
/// Never: the store opens in memory.
#[must_use]
pub fn progress() -> Fixture {
    let database = Arc::new(in_memory_store(&[Progress::set()]).expect("store"));
    let switch = Arc::new(Switch(Mutex::new(scope_at(0, &UserKey::Guest))));
    let scopes: Arc<dyn ScopeSource> = switch.clone();
    let store = Arc::new(StoredProgress::new(
        Arc::clone(&database),
        Arc::clone(&scopes),
    ));
    Fixture {
        progress: Progress::new(store, scopes),
        database,
        switch,
    }
}

/// What a save of the fixtures is made of.
#[derive(Debug, Clone, Copy)]
pub struct Spec {
    /// The number of the book.
    pub book: u32,
    /// The number of the chapter.
    pub chapter: u32,
    /// How the chapter is delivered.
    pub kind: ChapterKind,
    /// The number of pages, when known.
    pub total_pages: Option<u32>,
    /// The page index reached.
    pub page: u32,
}

/// A save of an image chapter of book 1: the chapter number, the pages and the page reached.
#[must_use]
pub fn image((chapter_number, pages, page): (u32, u32, u32)) -> Save {
    let spec = Spec {
        book: 1,
        chapter: chapter_number,
        kind: ChapterKind::Image,
        total_pages: Some(pages),
        page,
    };
    save(spec)
}

/// A save of any chapter.
#[must_use]
pub fn save(spec: Spec) -> Save {
    Save {
        target: Target {
            book: book(spec.book),
            chapter: chapter(spec.chapter),
            kind: spec.kind,
            total_pages: spec.total_pages,
        },
        page: spec.page,
        furthest: spec.page,
    }
}

/// A chapter of the fixtures with its book.
#[must_use]
pub fn chapter_ref(book_number: u32, chapter_number: u32) -> ChapterRef {
    ChapterRef {
        book: book(book_number),
        chapter: chapter(chapter_number),
    }
}

/// A save of the first page of a five-page image chapter, for the book and chapter numbers.
#[must_use]
pub fn opened(book_number: u32, chapter_number: u32) -> Save {
    let spec = Spec {
        book: book_number,
        chapter: chapter_number,
        kind: ChapterKind::Image,
        total_pages: Some(5),
        page: 0,
    };
    save(spec)
}
