//! The states of one chapter's download and the pure rules that move it between them.
//!
//! Nothing here reads the store, the clock or the disk: a rule takes the current state and what
//! happened, and returns the next state. The application layer stores it.

/// Why a queued chapter is not running yet (`DOWN-C2`, `DOWN-G3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Waiting {
    /// The rule of the book type wants an unmetered network and this one is not. The cause is
    /// named for the rule, not for Wi-Fi (`DOWN-G3`).
    UnmeteredNetwork,
    /// The server cannot be reached.
    Connection,
}

/// The seven reasons a chapter fails (`DOWN-C6`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Failure {
    /// The session ended; the user signs in again.
    SignInAgain,
    /// The disk is full, or less than the free space the rule keeps would remain.
    StorageFull,
    /// The server has no such chapter, or no content for it yet (`DOWN-C9`).
    NotFound,
    /// The account may not open the chapter (#946). Only the user tries it again: nothing tells the
    /// app that the access came back.
    NoAccess,
    /// A transfer timed out on every try.
    TimedOut,
    /// The server answered with an error on every try.
    Server,
    /// Anything else.
    Unknown,
}

/// How far the files of a running chapter are: files finished, over the files planned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Progress {
    finished: u32,
    planned: u32,
}

impl Progress {
    /// No file planned yet.
    pub const EMPTY: Self = Self {
        finished: 0,
        planned: 0,
    };

    /// `finished` files of `planned`; a count over the plan is cut to it.
    #[must_use]
    pub fn new(finished: u32, planned: u32) -> Self {
        Self {
            finished: finished.min(planned),
            planned,
        }
    }

    /// The files finished.
    #[must_use]
    pub const fn finished(self) -> u32 {
        self.finished
    }

    /// The files planned.
    #[must_use]
    pub const fn planned(self) -> u32 {
        self.planned
    }

    /// The sum of two progress values.
    #[must_use]
    pub const fn plus(self, other: Self) -> Self {
        Self {
            finished: self.finished.saturating_add(other.finished),
            planned: self.planned.saturating_add(other.planned),
        }
    }
}

/// A queued chapter: ready for a slot, or held by a cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Queued {
    /// Nothing holds it.
    Ready,
    /// Held until the cause passes.
    Waiting(Waiting),
}

/// The state of one chapter's download (`DOWN-C2`). A chapter with no record is not
/// downloaded, which is the absence of a state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    /// In the queue.
    Queued(Queued),
    /// Its files are being transferred.
    Running(Progress),
    /// Stopped by the user, or by a file that went missing; resumes on request.
    Paused,
    /// Stopped for a reason; tried again on request.
    Failed(Failure),
    /// Every file is complete under its final name.
    Done,
}

impl State {
    /// The state of a chapter just queued.
    pub const QUEUED: Self = Self::Queued(Queued::Ready);

    /// How far the files of this state are: the progress of a running chapter, else none.
    #[must_use]
    pub const fn progress(self) -> Progress {
        match self {
            Self::Running(progress) => progress,
            _ => Progress::EMPTY,
        }
    }
}

/// What a caller asks for one chapter (`DOWN-C1`, `DOWN-C4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Request {
    /// Queue a chapter that has no download.
    Download,
    /// Stop a queued or running chapter.
    Pause,
    /// Queue a paused chapter again.
    Resume,
    /// Queue a failed chapter again.
    Retry,
    /// Remove the download.
    Delete,
}

/// What a request does to the record of a chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The record takes this state, and is created when there was none.
    Set(State),
    /// The record goes.
    Remove,
    /// Nothing changes: the request does not apply to the state, as a selection that holds
    /// chapters of every state needs.
    Keep,
}

/// What a request does to a chapter in `current` (`None`: no record).
///
/// A request that does not apply keeps the record, so a selection of mixed chapters applies to
/// those it fits and leaves the rest; `Download` never touches a chapter that has a record.
#[must_use]
pub const fn request(current: Option<State>, asked: Request) -> Change {
    match (asked, current) {
        (Request::Download, None) | (Request::Resume, Some(State::Paused)) => {
            Change::Set(State::QUEUED)
        }
        (Request::Retry, Some(State::Failed(_))) => Change::Set(State::QUEUED),
        (Request::Pause, Some(State::Queued(_) | State::Running(_))) => Change::Set(State::Paused),
        (Request::Delete, Some(_)) => Change::Remove,
        _ => Change::Keep,
    }
}

/// What the engine reports about a chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// A slot took the chapter.
    Started,
    /// More files are finished.
    Advanced(Progress),
    /// Every file is finished.
    Finished,
    /// The chapter failed.
    Stopped(Failure),
    /// A cause holds the chapter back.
    Blocked(Waiting),
    /// The cause that held the chapter is gone.
    Unblocked,
}

/// Whether every file of the chapter has its final name and its length stored (`DOWN-C8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Completeness {
    /// Every file is complete; a chapter with no file is complete.
    Complete,
    /// A file is still to come.
    Incomplete,
}

/// Why an event was not applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    /// The event does not follow from the state.
    #[error("the event does not follow from the state")]
    Illegal {
        /// The state the chapter was in.
        from: State,
        /// The event that was refused.
        event: Event,
    },
    /// The chapter cannot be done while a file has no length stored.
    #[error("a file of the chapter is not complete")]
    FilesIncomplete,
}

/// The state after `event`.
///
/// # Errors
/// [`Refused`] when the event does not follow from `current`, or when a chapter is finished
/// with files left.
pub const fn event(current: State, event: Event, files: Completeness) -> Result<State, Refused> {
    match (current, event) {
        (State::Queued(Queued::Ready), Event::Started) => Ok(State::Running(Progress::EMPTY)),
        (State::Running(_), Event::Advanced(progress)) => Ok(State::Running(progress)),
        (State::Running(_), Event::Finished) => finished(files),
        (State::Queued(_) | State::Running(_), Event::Stopped(why)) => Ok(State::Failed(why)),
        (State::Queued(_) | State::Running(_), Event::Blocked(cause)) => {
            Ok(State::Queued(Queued::Waiting(cause)))
        }
        (State::Queued(Queued::Waiting(_)), Event::Unblocked) => Ok(State::QUEUED),
        (from, event) => Err(Refused::Illegal { from, event }),
    }
}

const fn finished(files: Completeness) -> Result<State, Refused> {
    match files {
        Completeness::Complete => Ok(State::Done),
        Completeness::Incomplete => Err(Refused::FilesIncomplete),
    }
}

/// What the files of a record look like on the disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Integrity {
    /// Every file is there under its final name with the length the record stores.
    Intact,
    /// A file is missing or has another length (`DOWN-C21`).
    Broken,
}

/// The state a record takes at the start (`DOWN-O4`, `DOWN-C21`).
///
/// A done record whose files are not intact becomes paused; a running one, whose work died with
/// the process, is planned again; the rest stay. A held one stays held: whether its cause has
/// passed is the engine's to say, and a chapter that is ready for a moment at every start would
/// ask for a run each time (#852).
#[must_use]
pub const fn reconcile(current: State, files: Integrity) -> State {
    match (current, files) {
        (State::Done, Integrity::Broken) => State::Paused,
        (State::Running(_), _) => State::QUEUED,
        (other, _) => other,
    }
}
