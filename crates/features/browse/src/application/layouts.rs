//! The layout choice of the device, one object for every books list screen (`BOOK-C8`).
//!
//! The store is read and written on blocking threads only, and the lock here is never held while
//! that happens, so a command on the main thread does not wait for it. One writer runs at a time
//! and writes the newest choice, so two quick choices never land in the wrong order; it belongs to
//! this object and not to a screen, so a choice made just before a screen closes is still stored.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::domain::{Columns, Layout, LayoutError, LayoutMode, LayoutStore};

/// One choice of the view options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutEdit {
    /// The layout.
    Mode(LayoutMode),
    /// The column count.
    Columns(Columns),
}

/// Whether the stored choice was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reading {
    Never,
    Started,
}

/// Whether a write runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Writer {
    Idle,
    Busy,
}

#[derive(Debug)]
struct Kept {
    reading: Reading,
    writer: Writer,
    /// Choices made before the stored one was read, which win over it.
    early: Vec<LayoutEdit>,
    /// The choice, once the store was read.
    chosen: Option<Layout>,
    /// What the store holds, or was last asked to.
    stored: Option<Layout>,
}

/// The layout choice, read once and written on each change.
#[derive(Debug)]
pub struct Layouts {
    store: Arc<dyn LayoutStore>,
    runtime: Handle,
    kept: Mutex<Kept>,
    told: watch::Sender<Option<Layout>>,
}

impl Layouts {
    /// The object over `store`. It reads nothing yet.
    #[must_use]
    pub fn new(store: Arc<dyn LayoutStore>, runtime: Handle) -> Self {
        let kept = Kept {
            reading: Reading::Never,
            writer: Writer::Idle,
            early: Vec::new(),
            chosen: None,
            stored: None,
        };
        Self {
            store,
            runtime,
            kept: Mutex::new(kept),
            told: watch::Sender::new(None),
        }
    }

    /// The choice, `None` until it is read, and each change.
    #[must_use]
    pub fn watch(&self) -> watch::Receiver<Option<Layout>> {
        self.told.subscribe()
    }

    /// The choice now, `None` until it is read.
    #[must_use]
    pub fn current(&self) -> Option<Layout> {
        *self.told.borrow()
    }
}

fn locked(layouts: &Layouts) -> MutexGuard<'_, Kept> {
    layouts.kept.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Starts the one read of the store. It returns at once.
pub(super) fn begin_reading(layouts: &Arc<Layouts>) {
    let before = std::mem::replace(&mut locked(layouts).reading, Reading::Started);
    if before == Reading::Never {
        let reader = Arc::clone(layouts);
        drop(layouts.runtime.spawn_blocking(move || read(&reader)));
    }
}

fn read(layouts: &Arc<Layouts>) {
    let found = layouts.store.read();
    settle(layouts, found);
}

/// Takes what the store answered; one that could not answer counts as no choice made.
fn settle(layouts: &Arc<Layouts>, found: Result<Option<Layout>, LayoutError>) {
    let stored = found.ok().flatten().unwrap_or_default();
    let mut kept = locked(layouts);
    kept.stored = Some(stored);
    let early = std::mem::take(&mut kept.early);
    let chosen = early.into_iter().fold(stored, edited);
    publish(layouts, &mut kept, chosen);
    drop(kept);
}

/// Makes a choice: it shows at once and is stored in the background. Before the stored choice was
/// read it shows with it, as soon as that arrives.
pub(super) fn change(layouts: &Arc<Layouts>, edit: LayoutEdit) {
    let mut kept = locked(layouts);
    match kept.chosen {
        Some(chosen) => publish(layouts, &mut kept, edited(chosen, edit)),
        None => kept.early.push(edit),
    }
}

const fn edited(layout: Layout, edit: LayoutEdit) -> Layout {
    match edit {
        LayoutEdit::Mode(mode) => Layout { mode, ..layout },
        LayoutEdit::Columns(columns) => Layout { columns, ..layout },
    }
}

fn publish(layouts: &Arc<Layouts>, kept: &mut Kept, chosen: Layout) {
    kept.chosen = Some(chosen);
    layouts.told.send_replace(Some(chosen));
    if kept.writer == Writer::Idle && kept.stored != kept.chosen {
        kept.writer = Writer::Busy;
        let writer = Arc::clone(layouts);
        drop(layouts.runtime.spawn_blocking(move || write(&writer)));
    }
}

/// Writes the newest choice until the store holds it.
fn write(layouts: &Layouts) {
    while let Some(layout) = unwritten(layouts) {
        // A write that fails is logged by the adapter; the choice holds until the process ends.
        layouts.store.write(layout).unwrap_or(());
    }
}

/// The choice the store does not hold yet; with none the writer is done.
fn unwritten(layouts: &Layouts) -> Option<Layout> {
    let mut kept = locked(layouts);
    if kept.stored == kept.chosen {
        kept.writer = Writer::Idle;
        return None;
    }
    kept.stored = kept.chosen;
    kept.chosen
}
