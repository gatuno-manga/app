//! The layout choice of the device over the real store (`BOOK-C8`).

use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use gatuno_browse::Browse;
use gatuno_browse::adapters::StoredLayout;
use gatuno_browse::application::Screen;
use gatuno_browse::domain::{
    Columns, Layout, LayoutError, LayoutMode, LayoutStore, Opening, State,
};
use gatuno_content::Content;
use gatuno_store::{Database, Migrations};
use gatuno_testkit::{FakeSecretStore, RefusedPort, check_sets_against_table};

use crate::common::{Told, open_stored};
use crate::rig::{Kept, Rig, real, until};

const fn has_layout(state: &State) -> bool {
    state.layout.is_some()
}

fn start(kept: &Kept) -> Rig {
    let port = RefusedPort::bind().expect("port");
    Rig::over(&port.uri(), kept, Arc::new(FakeSecretStore::new()))
}

async fn layout(screen: &Screen) -> Layout {
    until(screen, has_layout).await.layout.expect("read")
}

/// Waits until the store holds `wanted`.
async fn stored(database: &Arc<Database>, wanted: Layout) {
    let store = StoredLayout::new(Arc::clone(database));
    let written = async {
        while store.read() != Ok(Some(wanted)) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let done = tokio::time::timeout(Duration::from_secs(10), written).await;
    done.expect("the choice is stored");
}

#[test]
fn the_set_matches_the_crate_table() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let sets = [Content::set(), Browse::set()];
    let violations = check_sets_against_table(&root, &sets).expect("table");
    assert!(violations.is_empty(), "{violations:?}");
}

#[test]
fn the_choice_survives_the_close_of_the_screen_and_a_restart() {
    real(async {
        let kept = Kept::new();
        let rig = start(&kept);
        let screen = rig.browse.open(Opening::default());
        let first = layout(&screen).await;
        assert_eq!((first.mode, first.columns.count()), (LayoutMode::Grid, 2));
        screen.set_layout(LayoutMode::CoverOnly);
        screen.set_columns(Columns::new(4));
        let wanted = Layout {
            mode: LayoutMode::CoverOnly,
            columns: Columns::new(4),
        };
        assert_eq!(screen.state().layout, Some(wanted), "shown at once");
        // Closed at once: the write does not belong to the screen.
        screen.close();
        stored(&kept.database, wanted).await;
        drop(rig);
        let again = start(&kept).browse.open(Opening::default());
        assert_eq!(layout(&again).await, wanted);
    });
}

#[test]
fn a_second_screen_starts_with_the_choice_and_both_follow_a_change() {
    real(async {
        let rig = start(&Kept::new());
        let one = rig.browse.open(Opening::default());
        layout(&one).await;
        let two = rig.browse.open(Opening::default());
        assert!(has_layout(&two.state()), "known without a read");
        two.set_layout(LayoutMode::List);
        let list = |state: &State| {
            state
                .layout
                .is_some_and(|each| each.mode == LayoutMode::List)
        };
        until(&one, list).await;
    });
}

#[test]
fn a_count_outside_one_to_four_is_the_nearest_allowed() {
    let counts = [0, 1, 4, 5].map(|count| Columns::new(count).count());
    assert_eq!(counts, [1, 1, 4, 4]);
}

#[test]
fn a_stored_word_this_build_does_not_know_is_the_default() {
    real(async {
        let kept = Kept::new();
        let sql = "INSERT INTO browse_layout (id, mode, columns) VALUES (1, 'mosaic', 9)";
        kept.database.connection().execute_batch(sql).expect("row");
        let screen = start(&kept).browse.open(Opening::default());
        let found = layout(&screen).await;
        assert_eq!((found.mode, found.columns.count()), (LayoutMode::Grid, 4));
    });
}

fn locked<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A layout store whose calls wait while it is shut.
#[derive(Debug, Default)]
struct SlowLayouts {
    held: Mutex<Option<Layout>>,
    written: Mutex<Vec<Layout>>,
    shut: Mutex<bool>,
    moved: Condvar,
}

impl SlowLayouts {
    fn shut(&self) {
        *locked(&self.shut) = true;
    }

    fn release(&self) {
        *locked(&self.shut) = false;
        self.moved.notify_all();
    }

    fn pass(&self) {
        let shut = locked(&self.shut);
        drop(self.moved.wait_while(shut, |shut| *shut));
    }
}

impl LayoutStore for SlowLayouts {
    fn read(&self) -> Result<Option<Layout>, LayoutError> {
        self.pass();
        Ok(*locked(&self.held))
    }

    fn write(&self, layout: Layout) -> Result<(), LayoutError> {
        self.pass();
        locked(&self.written).push(layout);
        Ok(())
    }
}

const fn shape(mode: LayoutMode, columns: Columns) -> Layout {
    Layout { mode, columns }
}

#[test]
fn a_choice_made_before_the_stored_one_is_read_wins_and_waits_for_nothing() {
    real(async {
        let store = Arc::new(SlowLayouts::default());
        *locked(&store.held) = Some(shape(LayoutMode::CoverOnly, Columns::new(4)));
        store.shut();
        let harness = open_stored(Opening::default(), Told::Changes, store.clone());
        // The store is shut, so a command that waited for it would hang the test.
        harness.screen.set_columns(Columns::new(3));
        assert_eq!(harness.screen.state().layout, None, "not read yet");
        store.release();
        let merged = shape(LayoutMode::CoverOnly, Columns::new(3));
        assert_eq!(layout(&harness.screen).await, merged);
    });
}

#[test]
fn quick_choices_show_at_once_and_the_last_one_is_stored_last() {
    real(async {
        let store = Arc::new(SlowLayouts::default());
        let harness = open_stored(Opening::default(), Told::Changes, store.clone());
        layout(&harness.screen).await;
        store.shut();
        for mode in [LayoutMode::List, LayoutMode::CoverOnly, LayoutMode::Grid] {
            harness.screen.set_layout(mode);
        }
        harness.screen.set_columns(Columns::new(1));
        let last = shape(LayoutMode::Grid, Columns::new(1));
        assert_eq!(harness.screen.state().layout, Some(last));
        store.release();
        tokio::time::sleep(Duration::from_millis(200)).await;
        let stored = locked(&store.written).clone();
        assert_eq!(stored.last(), Some(&last));
    });
}
