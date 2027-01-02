//! The ports of the file transfer and the pure rules it follows: what a file is checked against,
//! and how the failure of a try becomes the failure of a chapter.

use std::fmt;
use std::time::Duration;

use gatuno_core::{ChapterId, RequestScope};

use crate::domain::file::{ByteCount, FileName};
use crate::domain::limits::Limits;
use crate::domain::ports::PortFuture;
use crate::domain::resume::{Head, Saved, Version};
use crate::domain::snapshot::Planned;
use crate::domain::state::Failure;
use crate::domain::throttle::Unplanned;

/// One file of a chapter as its manifest names it: where it is, what it is called on disk, and
/// its size when the manifest gives one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The final name in the directory of the chapter.
    pub name: FileName,
    /// The address of the file: a path of the server or a full URL.
    pub url: String,
    /// The size in bytes the manifest states.
    pub size: Option<ByteCount>,
}

/// Why the manifest of a chapter gave no plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanFailure {
    /// The server cannot be reached.
    Offline,
    /// The request timed out.
    TimedOut,
    /// The server said to come back later (502, 503, 504).
    Busy,
    /// The chapter has no content to download: the server does not have it, or has none yet
    /// (`DOWN-C9`).
    NotFound,
    /// The session ended.
    SessionEnded,
    /// The account may not open the chapter.
    NoAccess,
    /// The server answered with an error that coming back will not mend.
    Server,
    /// Anything else.
    Unknown,
}

impl PlanFailure {
    /// Whether another try may succeed: a timeout, or a server that is busy (`DOWN-C12`).
    #[must_use]
    pub const fn is_transient(self) -> bool {
        matches!(self, Self::TimedOut | Self::Busy)
    }

    /// The failure of the chapter when the tries are spent or the failure is not transient.
    #[must_use]
    pub const fn failure(self) -> Failure {
        match self {
            Self::TimedOut => Failure::TimedOut,
            Self::Busy | Self::Server => Failure::Server,
            Self::NotFound => Failure::NotFound,
            Self::SessionEnded => Failure::SignInAgain,
            Self::NoAccess => Failure::NoAccess,
            Self::Offline | Self::Unknown => Failure::Unknown,
        }
    }
}

/// The manifests of the chapters, as `content` fetches them.
pub trait Manifests: Send + Sync + fmt::Debug {
    /// One attempt to learn the files of a chapter from the server; `receive` is how long the
    /// server has to answer. The request is sent once, also after "too many requests": the retries and the
    /// waits are the caller's.
    fn plan<'port>(
        &'port self,
        chapter: &'port ChapterId,
        receive: Duration,
    ) -> PortFuture<'port, Result<Planned, Unplanned>>;
}

/// Why a try of a file got nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FetchFailure {
    /// The host of the file cannot be reached: the server, or another one.
    Offline,
    /// The request timed out, or the connection broke before the body ended.
    TimedOut,
    /// The server answered with an error status.
    Server,
    /// The server has no such file.
    NotFound,
    /// The session ended.
    SessionEnded,
    /// The server answered with a status that is no failure of its own (401, 403, 410).
    Refused,
    /// "Too many requests" (429), with the wait the server named. The transfer waits and asks again, so
    /// it ends no try.
    TooMany(Option<Duration>),
    /// The answer is a web page or something else that is no file of a chapter, as a captive portal
    /// sends it.
    NotTheFile,
    /// The file has no such part (416): the bytes saved are not of the file it has now.
    NoSuchPart,
    /// Anything else.
    Unknown,
}

impl FetchFailure {
    /// Whether another try may succeed.
    #[must_use]
    pub const fn is_transient(self) -> bool {
        matches!(
            self,
            Self::TimedOut
                | Self::Server
                | Self::TooMany(_)
                | Self::NotTheFile
                | Self::Refused
                | Self::NoSuchPart
                | Self::Unknown
        )
    }

    /// The failure of the chapter when the tries are spent or the failure is not transient.
    #[must_use]
    pub const fn failure(self) -> Failure {
        match self {
            Self::TimedOut => Failure::TimedOut,
            Self::Server | Self::TooMany(_) | Self::NotTheFile => Failure::Server,
            Self::NotFound => Failure::NotFound,
            Self::SessionEnded => Failure::SignInAgain,
            Self::Offline | Self::Refused | Self::NoSuchPart | Self::Unknown => Failure::Unknown,
        }
    }
}

/// The body of a response, part by part, as the server sent it: nothing is decoded.
pub trait Body: Send + fmt::Debug {
    /// The next part, `None` at the clean end of the body.
    ///
    /// # Errors
    /// [`FetchFailure`] when the body ends with a transport error or a part is too late.
    fn next(&mut self) -> PortFuture<'_, Result<Option<Vec<u8>>, FetchFailure>>;
}

/// An answer to a request for a file: its head and its body.
#[derive(Debug)]
pub struct Incoming {
    /// What it says of itself.
    pub head: Head,
    /// The body.
    pub body: Box<dyn Body>,
}

/// A file to ask for: its address, and the bytes there are of it.
#[derive(Debug, Clone, Copy)]
pub struct Asked<'file> {
    /// Where it is.
    pub url: &'file str,
    /// What is saved, to ask for the rest only.
    pub saved: Option<&'file Saved>,
}

/// The server, as the file transfer asks it for files. Every request goes through the one HTTP
/// client of the app.
pub trait Network: Send + Sync + fmt::Debug {
    /// Opens a file: the answer is here when its head is, with the body still to read. With saved
    /// bytes it asks for the bytes after those, if the file is still the version they are of; the answer
    /// may be the whole file or another part all the same ([`Saved::judge`]).
    ///
    /// # Errors
    /// [`FetchFailure`] for a failure before the body, or an error status.
    fn open<'port>(
        &'port self,
        asked: Asked<'port>,
        receive: Duration,
    ) -> PortFuture<'port, Result<Incoming, FetchFailure>>;
}

/// Why a write to the disk failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteFailure {
    /// There is no space left.
    Full,
    /// Anything else.
    Other,
}

/// A file being written under a temporary name.
///
/// It becomes a file under its final name only when [`Partial::finish`] is awaited. A value dropped before that deletes the temporary file,
/// unless it was made with a [`Version`]: then the bytes stay for [`Sink::saved`].
pub trait Partial: Send + fmt::Debug {
    /// Appends bytes. After a failure the file is not kept.
    ///
    /// # Errors
    /// [`WriteFailure::Full`] when the disk is full.
    fn write<'port>(
        &'port mut self,
        bytes: &'port [u8],
    ) -> PortFuture<'port, Result<(), WriteFailure>>;

    /// Flushes the file and renames it to `name` in the directory of its chapter, and answers
    /// the length it has on disk.
    ///
    /// # Errors
    /// [`WriteFailure`] when the file could not be flushed or renamed; no file is left.
    fn finish(self: Box<Self>, name: &FileName) -> PortFuture<'_, Result<ByteCount, WriteFailure>>;

    /// An empty file beside this one, for the whole file again. What is saved here stays until the new
    /// file is longer or gets its final name, and the new one is deleted when neither came.
    ///
    /// # Errors
    /// [`WriteFailure`] when it cannot be made; what is saved stays.
    fn beside(
        self: Box<Self>,
        version: Option<&Version>,
    ) -> PortFuture<'_, Result<Box<dyn Partial>, WriteFailure>>;

    /// Deletes the temporary file, also one that would be kept: its bytes are no use.
    /// It returns when the file is gone, so that the free space counts without it.
    fn discard(self: Box<Self>) -> PortFuture<'static, ()>;
}

/// The saved bytes of a file, and the file to go on writing.
#[derive(Debug)]
pub struct Resumed {
    /// What is on disk.
    pub saved: Saved,
    /// The file, which appends after it.
    pub partial: Box<dyn Partial>,
}

/// Where the files are written.
///
/// A chapter has one temporary file at a time. A call waits until the transfer that had the last one
/// is done with it, also with a write it was stopped in the middle of, so that no two write to one.
pub trait Sink: Send + Sync + fmt::Debug {
    /// The bytes an earlier transfer left of `source`. What is there of another file or version is
    /// deleted.
    fn saved<'port>(
        &'port self,
        chapter: &'port ChapterId,
        source: &'port Source,
    ) -> PortFuture<'port, Option<Resumed>>;

    /// Opens an empty temporary file for a file of `chapter`, in place of one that is there. With
    /// `version` its bytes are kept when the transfer is cut off.
    ///
    /// # Errors
    /// [`WriteFailure`] when it cannot be made.
    fn create<'port>(
        &'port self,
        chapter: &'port ChapterId,
        version: Option<&'port Version>,
    ) -> PortFuture<'port, Result<Box<dyn Partial>, WriteFailure>>;

    /// Returns when every file that was let go has had its last write: with that the run has ended.
    fn settled(&self) -> PortFuture<'_, ()>;

    /// The bytes still free on the disk of the download directory; `None` when that is not
    /// known.
    fn free(&self) -> Option<ByteCount>;
}

/// Whether the server answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// The server answers, or nothing has disproved it yet.
    Reachable,
    /// The server does not answer.
    Unreachable,
}

/// Whether the server answers, as a value that changes.
pub trait Reach: Send + Sync + fmt::Debug {
    /// A handle on the value.
    fn watch(&self) -> Box<dyn ReachWatch>;

    /// Whether the server answers, once no check that is due could still say otherwise: the value
    /// of a new process is "reachable" until something disproves it. It waits one timeout at most.
    fn settled(&self) -> PortFuture<'_, Link>;
}

/// A handle on whether the server answers.
pub trait ReachWatch: Send + fmt::Debug {
    /// Whether it answers now.
    fn current(&self) -> Link;

    /// Waits for the next change; `None` when the source is gone.
    fn changed(&mut self) -> PortFuture<'_, Option<Link>>;
}

/// The scope of the session, read when an operation starts and again before a write.
pub trait Scopes: Send + Sync + fmt::Debug {
    /// The (generation, user) of the session now.
    fn current(&self) -> RequestScope;

    /// A handle that wakes when the scope may have changed, so that a run notices a sign-out or
    /// another user while it waits (#761).
    fn watch(&self) -> Box<dyn ScopeWatch>;
}

/// A handle on the scope of the session.
pub trait ScopeWatch: Send + fmt::Debug {
    /// Waits until the scope may have changed since the handle was made or last woke; never
    /// returns when the source is gone.
    fn changed(&mut self) -> PortFuture<'_, ()>;
}

/// Whether the bytes written are the file asked for (`DOWN-C8`).
///
/// They equal the `Content-Length` when the response declared one, and the size of the manifest
/// when it stated one. With no length to check against, a body that ended cleanly is complete.
#[must_use]
pub fn is_complete(
    written: ByteCount,
    declared: Option<ByteCount>,
    stated: Option<ByteCount>,
) -> bool {
    declared.is_none_or(|length| length == written) && stated.is_none_or(|size| size == written)
}

/// What a file needs from the disk: its own length, when known, and what the transfers already
/// running declared. A file of unknown length still owes the others' share, so the floor holds.
#[must_use]
pub fn needed(own: Option<ByteCount>, others: ByteCount) -> ByteCount {
    own.map_or(others, |bytes| bytes.plus(others))
}

/// Whether a file of the size it will have fits: what remains free after it must reach the
/// limit (`DOWN-C12`). A disk that cannot say how much is free is trusted.
#[must_use]
pub fn has_room(free: Option<ByteCount>, incoming: Option<ByteCount>, limits: &Limits) -> bool {
    free.is_none_or(|bytes| {
        let after = bytes
            .get()
            .saturating_sub(incoming.map_or(0, ByteCount::get));
        after >= limits.min_free.get()
    })
}
