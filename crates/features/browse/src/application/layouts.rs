//! The layout choice of the device, one object for every books list screen (`BOOK-C8`).
//!
//! The store is read and written on blocking threads only, and the lock here is never held while
//! that happens, so a command on the main thread does not wait for it. One worker runs at a time
//! and writes the newest choice, so two quick choices never land in the wrong order; it belongs to
//! this object and not to a screen, so a choice made just before a screen closes is still stored.
//!
//! A step that fails is not repeated on its own: the next choice, or the next screen that opens,
//! tries again. Nothing is written before the stored choice was read, because a choice changes one
//! part and the other one would be overwritten with the default.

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

/// Whether the worker runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Worker {
    Idle,
    Busy,
}

/// What the user chose while the stored choice was not known, which wins over it.
#[derive(Debug, Clone, Copy, Default)]
struct Early {
    mode: Option<LayoutMode>,
    columns: Option<Columns>,
}

impl Early {
    const fn add(&mut self, edit: LayoutEdit) {
        match edit {
            LayoutEdit::Mode(mode) => self.mode = Some(mode),
            LayoutEdit::Columns(columns) => self.columns = Some(columns),
        }
    }

    fn over(self, stored: Layout) -> Layout {
        Layout {
            mode: self.mode.unwrap_or(stored.mode),
            columns: self.columns.unwrap_or(stored.columns),
        }
    }
}

#[derive(Debug)]
struct Kept {
    worker: Worker,
    early: Early,
    /// The choice shown, once the store answered or failed to.
    chosen: Option<Layout>,
    /// What the store holds, `None` until it was read.
    stored: Option<Layout>,
    /// The step that failed last, until a choice or a screen asks for it again.
    failed: Option<Step>,
}

/// What the store has to do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Read,
    Write(Layout),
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
            worker: Worker::Idle,
            early: Early::default(),
            chosen: None,
            stored: None,
            failed: None,
        };
        Self {
            store,
            runtime,
            kept: Mutex::new(kept),
            told: watch::Sender::new(None),
        }
    }

    /// The choice, `None` until it is read, and each change. A store that cannot answer shows the
    /// default.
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

/// Starts what the store has to do for a screen that opens: the read, or again a step that failed.
/// It returns at once.
pub(super) fn begin(layouts: &Arc<Layouts>) {
    wake(layouts, &mut locked(layouts));
}

/// Makes a choice: it shows at once and is stored in the background. Before the store answered it
/// shows with the stored choice, as soon as that arrives.
pub(super) fn change(layouts: &Arc<Layouts>, edit: LayoutEdit) {
    let mut kept = locked(layouts);
    if kept.stored.is_none() {
        kept.early.add(edit);
    }
    if let Some(chosen) = kept.chosen {
        show(layouts, &mut kept, edited(chosen, edit));
    }
    wake(layouts, &mut kept);
    drop(kept);
}

const fn edited(layout: Layout, edit: LayoutEdit) -> Layout {
    match edit {
        LayoutEdit::Mode(mode) => Layout { mode, ..layout },
        LayoutEdit::Columns(columns) => Layout { columns, ..layout },
    }
}

fn show(layouts: &Layouts, kept: &mut Kept, chosen: Layout) {
    kept.chosen = Some(chosen);
    layouts.told.send_replace(Some(chosen));
}

/// Starts the worker, unless it runs or has nothing to do. A step that failed is due again, also
/// for a worker that is about to end.
fn wake(layouts: &Arc<Layouts>, kept: &mut Kept) {
    kept.failed = None;
    if kept.worker == Worker::Idle && due(kept).is_some() {
        kept.worker = Worker::Busy;
        let worker = Arc::clone(layouts);
        drop(layouts.runtime.spawn_blocking(move || work(&worker)));
    }
}

fn due(kept: &Kept) -> Option<Step> {
    if kept.stored.is_none() {
        return Some(Step::Read);
    }
    let unwritten = kept.chosen.filter(|_| kept.stored != kept.chosen);
    unwritten.map(Step::Write)
}

/// Reads the store, then writes the newest choice until the store holds it.
fn work(layouts: &Layouts) {
    while let Some(step) = next(layouts) {
        match step {
            Step::Read => settle(layouts, layouts.store.read()),
            Step::Write(layout) => written(layouts, layout, layouts.store.write(layout)),
        }
    }
}

/// The next step; with none, or only the one that just failed, the worker is done.
fn next(layouts: &Layouts) -> Option<Step> {
    let mut kept = locked(layouts);
    let step = due(&kept).filter(|step| kept.failed != Some(*step));
    if step.is_none() {
        kept.worker = Worker::Idle;
    }
    step
}

/// Takes what the store answered. One that could not answer shows the default and stays unread.
fn settle(layouts: &Layouts, found: Result<Option<Layout>, LayoutError>) {
    let mut kept = locked(layouts);
    kept.failed = found.err().map(|_| Step::Read);
    kept.stored = found.map(Option::unwrap_or_default).ok();
    let chosen = kept.early.over(kept.stored.unwrap_or_default());
    show(layouts, &mut kept, chosen);
    drop(kept);
}

/// Notes what the store holds after a write. One that failed left it as it was.
fn written(layouts: &Layouts, layout: Layout, done: Result<(), LayoutError>) {
    let mut kept = locked(layouts);
    match done {
        Ok(()) => kept.stored = Some(layout),
        Err(LayoutError) => kept.failed = Some(Step::Write(layout)),
    }
}
