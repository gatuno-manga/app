//! `UniFFI` bindings of the reading history of `gatuno-home` (#132).
//!
//! [`Home::open_latest_reads`] builds a [`LatestReadsScreen`], which takes no input, reads at once
//! and holds the history in one state with a stream. Nothing of it is a message string: a book
//! that is not saved has no title, and a chapter left on a page says its number.
//!
//! The state read is always of the user now: after a sign-out no entry of the user before is in
//! it, also before the object has seen the change.

use std::sync::Arc;

use gatuno_core::{BookId, ChapterId, ErrorCode};
use gatuno_home::domain::{self as model};
use gatuno_home::{LatestScreen, LatestWatch};

use crate::gate::Gate;
use crate::home::Home;
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

#[uniffi::export]
impl Home {
    /// The screen of the reading history. The caller closes it when the screen leaves the back
    /// stack. A guest can open it.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open_latest_reads(&self) -> Result<Arc<LatestReadsScreen>, ErrorCode> {
        let (inner, gate) = self.parts();
        gate.enter()?;
        Ok(Arc::new(LatestReadsScreen {
            screen: inner.open_latest_reads(),
            gate: gate.clone(),
        }))
    }
}

/// The screen object of the reading history.
#[derive(Debug, uniffi::Object)]
pub struct LatestReadsScreen {
    screen: LatestScreen,
    gate: Gate,
}

#[uniffi::export]
impl LatestReadsScreen {
    /// The state now; it touches memory only.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<LatestReadsState, ErrorCode> {
        self.gate.enter()?;
        Ok(LatestReadsState::from(self.screen.state()))
    }

    /// Tells `listener` the state now and then each change, until the subscription is cancelled.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn LatestReadsStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingState(self.screen.watch());
        self.gate.subscribe(watched, StateSink(listener))
    }

    /// Reads the next older days, which the list asks for near its end.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn older(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.older();
        Ok(())
    }

    /// Reads again what failed, and asks again for what got no answer.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn retry(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.retry();
        Ok(())
    }

    /// The screen came on the display: it reads the history again.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn shown(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.shown();
        Ok(())
    }

    /// The screen left the display: it reads nothing until it is shown.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn hidden(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.hidden();
        Ok(())
    }

    /// Ends the reads and the watches of the screen; every later command does nothing. Not named
    /// `close`: that would collide with `close()` of the generated `Disposable` in Kotlin.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn finish(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.close();
        Ok(())
    }
}

/// Whose history it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LatestReadsViewer {
    /// Not signed in.
    Guest,
    /// A signed-in user.
    Account,
}

/// What the page is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LatestReadsPhase {
    /// The first read has not ended.
    Loading,
    /// There is nothing read.
    Empty,
    /// There are entries.
    Shown,
    /// The history could not be read and there is nothing to show.
    Failed,
}

/// What follows the entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LatestReadsMore {
    /// Nothing.
    End,
    /// Older days, read when asked.
    Older,
    /// Older days that could not be read.
    Failed,
}

/// Where the chapter was left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LatestReadPlace {
    /// On a page.
    Page {
        /// Its number, from 1.
        number: u32,
    },
    /// Finished.
    Completed,
}

/// One book on one day.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LatestRead {
    /// The book.
    pub book_id: BookId,
    /// The chapter of it read last that day.
    pub chapter_id: ChapterId,
    /// The title; `None` while the book is not saved on this device.
    pub title: Option<String>,
    /// The URL of the cover.
    pub cover: Option<String>,
    /// The number of the chapter, when it is known.
    pub number: Option<f64>,
    /// Where it was left.
    pub place: LatestReadPlace,
    /// When it was read, in milliseconds since the Unix epoch.
    pub read_at_millis: i64,
    /// The day, in days since 1970-01-01 in the time zone of the device.
    pub epoch_day: i64,
    /// How many more chapters of the book were read that day.
    pub others: u32,
}

/// The state of the screen.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LatestReadsState {
    /// Whose history it is.
    pub viewer: LatestReadsViewer,
    /// What the page is.
    pub phase: LatestReadsPhase,
    /// The entries, the most recent first.
    pub reads: Vec<LatestRead>,
    /// What follows them.
    pub more: LatestReadsMore,
}

impl From<model::LatestRead> for LatestRead {
    fn from(read: model::LatestRead) -> Self {
        Self {
            book_id: read.book_id,
            chapter_id: read.chapter_id,
            title: read.title,
            cover: read.cover,
            number: read.number,
            place: read.place.into(),
            read_at_millis: read.read_at_millis,
            epoch_day: read.day,
            others: read.others,
        }
    }
}

impl From<model::LatestPlace> for LatestReadPlace {
    fn from(place: model::LatestPlace) -> Self {
        match place {
            model::LatestPlace::Page { number } => Self::Page { number },
            model::LatestPlace::Completed => Self::Completed,
        }
    }
}

impl From<model::Viewer> for LatestReadsViewer {
    fn from(viewer: model::Viewer) -> Self {
        match viewer {
            model::Viewer::Guest => Self::Guest,
            model::Viewer::Account => Self::Account,
        }
    }
}

impl From<model::LatestPhase> for LatestReadsPhase {
    fn from(phase: model::LatestPhase) -> Self {
        match phase {
            model::LatestPhase::Loading => Self::Loading,
            model::LatestPhase::Empty => Self::Empty,
            model::LatestPhase::Shown => Self::Shown,
            model::LatestPhase::Failed => Self::Failed,
        }
    }
}

impl From<model::LatestMore> for LatestReadsMore {
    fn from(more: model::LatestMore) -> Self {
        match more {
            model::LatestMore::End => Self::End,
            model::LatestMore::Older => Self::Older,
            model::LatestMore::Failed => Self::Failed,
        }
    }
}

impl From<model::Latest> for LatestReadsState {
    fn from(state: model::Latest) -> Self {
        Self {
            viewer: state.viewer.into(),
            phase: state.phase.into(),
            reads: state.reads.into_iter().map(LatestRead::from).collect(),
            more: state.more.into(),
        }
    }
}

/// Who is told the state of the screen. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait LatestReadsStateListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: LatestReadsState) -> Result<(), ListenerFailure>;
    /// The screen is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

struct StateSink(Arc<dyn LatestReadsStateListener>);

impl Listener for StateSink {
    type Value = LatestReadsState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

struct WatchingState(LatestWatch);

impl Watched for WatchingState {
    type Value = LatestReadsState;

    fn current(&self) -> LatestReadsState {
        LatestReadsState::from(self.0.current())
    }

    async fn changed(&mut self) -> Option<LatestReadsState> {
        self.0.changed().await.map(LatestReadsState::from)
    }
}
