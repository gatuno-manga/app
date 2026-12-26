//! One file of a chapter: its tries, each of which goes on from the bytes the last one saved
//! (`DOWN-G2`, #897) when the server says that the file is still the same.
//!
//! The lints of the workspace allow one block in a function and none in a method, so the loops
//! and the branches are free functions over a [`Task`].

use std::cmp::Ordering::Less;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::application::task::{Stop, Task, pause};
use crate::domain::{
    Asked, Body, ByteCount, Failure, FetchFailure, FileKind, FileName, Incoming, Partial,
    PortFuture, Portion, RESUMABLE, Reply, Resumed, Source, Version, WriteFailure, has_room,
    is_complete, needed,
};

/// How one try of a file ended, when it did not give the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Try {
    /// Another try may succeed; the failure is what the chapter gets if none does.
    Again(FetchFailure),
    /// No other try is made.
    Final(Stop),
}

const NOT_THE_FILE: Try = Try::Again(FetchFailure::NotTheFile);

const FULL: Try = Try::Final(Stop::Failed(Failure::StorageFull));

const fn fatal(failure: FetchFailure) -> Try {
    Try::Final(Stop::Failed(failure.failure()))
}

impl Try {
    const fn of(failure: FetchFailure) -> Self {
        match failure {
            FetchFailure::Offline => Self::Final(Stop::Offline),
            FetchFailure::NotFound | FetchFailure::SessionEnded => fatal(failure),
            other => Self::Again(other),
        }
    }

    const fn written(failure: WriteFailure) -> Self {
        match failure {
            WriteFailure::Full => FULL,
            WriteFailure::Other => Self::Again(FetchFailure::Unknown),
        }
    }
}

/// The tries of a file (`DOWN-C12`): three in all, counted anew after one that brought
/// [`RESUMABLE`] bytes more than any before it. A large file over a connection that keeps
/// breaking so ends, and a server that cuts every answer after a few bytes gets its three
/// tries: each time the count starts again the file has grown, up to its length.
#[derive(Debug)]
struct Tries {
    most: u32,
    left: u32,
    made: u32,
    /// The most bytes of the file there were after a try.
    reached: ByteCount,
    /// How many requests for the rest in a row the server answered with an error.
    refused: u32,
    last: FetchFailure,
}

/// The errors in answer to a request for the rest after which the whole file is asked for. One may
/// pass by itself.
const REFUSALS: u32 = 2;

/// What a try says of the ranges of the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Ranges {
    /// Nothing: no answer came, whatever the reason. The connection may be bad, and the saved bytes
    /// must not go for that.
    #[default]
    Unsaid,
    /// It answered a request for the rest with an error.
    Refused,
    /// It gave the rest, or the whole file was asked for.
    Fine,
}

/// What a try asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    /// What is missing.
    Rest,
    /// The whole file, whatever is saved.
    Whole,
}

/// What a try leaves for the count of the next ones.
#[derive(Debug, Default)]
struct Trace {
    /// The bytes it went on from.
    from: ByteCount,
    /// The bytes there were at its end, when they are kept.
    reached: ByteCount,
    ranges: Ranges,
}

impl Trace {
    fn has_grown(&self) -> bool {
        self.reached > self.from
    }
}

impl Tries {
    const fn new(most: u32) -> Self {
        Self {
            most,
            left: most,
            made: 0,
            reached: ByteCount::new(0),
            refused: 0,
            last: FetchFailure::Unknown,
        }
    }

    /// What the next try asks for, `None` when there is none: the whole file once the server refused
    /// the rest [`REFUSALS`] times in a row, since one that fails on ranges must not keep the chapter
    /// from ever ending.
    const fn next(&self) -> Option<Ask> {
        match (self.left, self.refused) {
            (0, _) => None,
            (_, REFUSALS..) => Some(Ask::Whole),
            _ => Some(Ask::Rest),
        }
    }

    fn missed(&mut self, failure: FetchFailure, trace: &Trace) {
        let goal = self.reached.max(trace.from).plus(RESUMABLE);
        self.left = match trace.reached.cmp(&goal) {
            Less => self.left.saturating_sub(1),
            _ => self.most,
        };
        self.made = self.made.saturating_add(1);
        self.reached = self.reached.max(trace.from).max(trace.reached);
        self.refused = match trace.ranges {
            Ranges::Unsaid => self.refused,
            Ranges::Refused => self.refused.saturating_add(1),
            Ranges::Fine => 0,
        };
        self.last = failure;
    }
}

/// The file with the tries it has.
pub(super) async fn fetch(task: &Task, source: &Source) -> Result<ByteCount, Stop> {
    let mut tries = Tries::new(task.limits().file_tries);
    while let Some(ask) = tries.next() {
        pause(task, tries.made).await;
        // A hold before a retry ends the work as held, so it spends no try and fails nothing.
        task.admit()?;
        let mut trace = Trace::default();
        let ended = attempt(task, source, (ask, &mut trace)).await;
        note_progress(task, &trace);
        match ended {
            Ok(length) => return Ok(length),
            Err(Try::Final(stop)) => return Err(stop),
            Err(Try::Again(failure)) => tries.missed(failure, &trace),
        }
    }
    Err(Stop::Failed(tries.last.failure()))
}

/// A host that brings bytes is not away: the pauses of the chapter start over (#864).
fn note_progress(task: &Task, trace: &Trace) {
    if trace.has_grown() {
        task.reached_host();
    }
}

/// An answer that gives the file, or what is missing of it.
struct Transfer {
    /// The bytes that are saved: none for the whole file.
    from: ByteCount,
    /// The length of the whole file, when the answer says it.
    total: Option<ByteCount>,
    /// The version of the bytes, when a cut may go on from them.
    version: Option<Version>,
    /// The file to go on writing; none for one that starts.
    partial: Option<Box<dyn Partial>>,
    /// The saved bytes to write the whole file beside.
    saved: Option<Box<dyn Partial>>,
    /// How long the file has to be more than: the saved bytes it would take the place of.
    least: ByteCount,
    body: Box<dyn Body>,
}

impl Transfer {
    fn whole(source: &Source, incoming: Incoming) -> Self {
        Self {
            from: ByteCount::default(),
            total: incoming.head.declared,
            version: Version::of(source, &incoming.head),
            partial: None,
            saved: None,
            least: ByteCount::default(),
            body: incoming.body,
        }
    }

    fn rest(Resumed { saved, partial }: Resumed, incoming: Incoming) -> Self {
        Self {
            from: saved.length,
            total: Some(saved.version.total),
            version: Some(saved.version),
            partial: Some(partial),
            saved: None,
            least: ByteCount::default(),
            body: incoming.body,
        }
    }

    /// The bytes it still brings, as far as anything says: what is saved is on the disk already and
    /// the free space counts it as used.
    fn missing(&self, source: &Source) -> Option<ByteCount> {
        let total = self.total.or(source.size)?;
        Some(ByteCount::new(total.get().saturating_sub(self.from.get())))
    }
}

/// Opens the file: from the saved bytes when there are any and the server has the same version, else
/// from the start.
async fn open(
    task: &Task,
    source: &Source,
    (ask, trace): (Ask, &mut Trace),
) -> Result<Transfer, Try> {
    let sink = &task.shared.gear.sink;
    let resumed = sink.saved(&task.chapter, source).await;
    let opened = match (resumed, ask) {
        (Some(resumed), Ask::Rest) => open_rest(task, source, (resumed, trace)).await?,
        (Some(resumed), Ask::Whole) => Some(open_beside(task, source, (resumed, trace)).await?),
        (None, _) => None,
    };
    match opened {
        Some(transfer) => Ok(transfer),
        None => open_whole(task, source).await,
    }
}

/// Asks for the whole file and keeps the saved bytes, which the new file only takes the place of once
/// it is longer: the connection may break again. An answer of another version makes them useless.
async fn open_beside(
    task: &Task,
    source: &Source,
    (resumed, trace): (Resumed, &mut Trace),
) -> Result<Transfer, Try> {
    trace.from = resumed.saved.length;
    trace.reached = trace.from;
    trace.ranges = Ranges::Fine;
    let incoming = ask_whole(task, source).await?;
    replacing(source, resumed, incoming).await
}

async fn open_whole(task: &Task, source: &Source) -> Result<Transfer, Try> {
    let incoming = ask_whole(task, source).await?;
    let incoming = vetted(source, incoming).await?;
    Ok(Transfer::whole(source, incoming))
}

async fn ask_whole(task: &Task, source: &Source) -> Result<Incoming, Try> {
    let network = &task.shared.gear.network;
    let receive = task.limits().file_receive;
    let asked = Asked {
        url: &source.url,
        saved: None,
    };
    network.open(asked, receive).await.map_err(Try::of)
}

/// The whole file in the place of the saved bytes. Another version of the server makes them useless at
/// once. An answer that is of the same one or does not say is written beside them, and only counts when
/// it is longer: it may be the page of a portal, or be cut again.
async fn replacing(source: &Source, resumed: Resumed, incoming: Incoming) -> Result<Transfer, Try> {
    let incoming = vetted(source, incoming).await?;
    let Resumed { saved, partial } = resumed;
    if saved.is_outdated_by(&incoming.head) {
        partial.discard().await;
        return Ok(Transfer::whole(source, incoming));
    }
    let transfer = Transfer {
        saved: Some(partial),
        least: saved.length,
        ..Transfer::whole(source, incoming)
    };
    is_longer(transfer.total, transfer.least)
        .then_some(transfer)
        .ok_or(NOT_THE_FILE)
}

/// Whether a file of the length `total`, if that is known, is longer than what is saved.
fn is_longer(total: Option<ByteCount>, saved: ByteCount) -> bool {
    total.is_none_or(|total| total > saved || saved == ByteCount::default())
}

/// The answer, when it can be the whole file: not a part nobody asked for, not a web page, and of the
/// size the manifest states. The first bytes of a document are read for it. Nothing was written and
/// nothing deleted yet, so what is refused here costs nothing.
async fn vetted(source: &Source, incoming: Incoming) -> Result<Incoming, Try> {
    let head = &incoming.head;
    let kind = FileKind::of(&source.name);
    let sized = source.size.is_none() || head.declared.is_none() || head.declared == source.size;
    let whole = head.portion == Portion::Whole && sized;
    whole
        .then_some(())
        .ok_or(Try::Again(FetchFailure::Unknown))?;
    let allowed = kind.allows(head.media.as_deref());
    allowed.then_some(()).ok_or(NOT_THE_FILE)?;
    match kind.magic() {
        [] => Ok(incoming),
        magic => begins_with(magic, incoming).await,
    }
}

/// The answer, when its body starts with `magic`; the bytes read for it stay in the body.
async fn begins_with(magic: &[u8], incoming: Incoming) -> Result<Incoming, Try> {
    let Incoming { head, mut body } = incoming;
    let mut first = Vec::new();
    while first.len() < magic.len() {
        let next = body.next().await.map_err(Try::of)?;
        first.extend(next.ok_or(NOT_THE_FILE)?);
    }
    let body = Box::new(Begun {
        first: Some(first),
        rest: body,
    });
    let right = body.starts_with(magic);
    right.then_some(Incoming { head, body }).ok_or(NOT_THE_FILE)
}

/// A body of which the first bytes were read.
#[derive(Debug)]
struct Begun {
    first: Option<Vec<u8>>,
    rest: Box<dyn Body>,
}

impl Begun {
    fn starts_with(&self, magic: &[u8]) -> bool {
        let first = self.first.as_ref();
        first.is_some_and(|bytes| bytes.starts_with(magic))
    }
}

impl Body for Begun {
    fn next(&mut self) -> PortFuture<'_, Result<Option<Vec<u8>>, FetchFailure>> {
        match self.first.take() {
            Some(first) => Box::pin(std::future::ready(Ok(Some(first)))),
            None => self.rest.next(),
        }
    }
}

/// Asks for the bytes after the saved ones; `None` when the answer is of no use, so that the whole
/// file has to be asked for. The saved bytes go unless they are gone on from, or the server gave no
/// answer about them: a failure may pass.
async fn open_rest(
    task: &Task,
    source: &Source,
    (resumed, trace): (Resumed, &mut Trace),
) -> Result<Option<Transfer>, Try> {
    trace.from = resumed.saved.length;
    trace.reached = trace.from;
    let network = &task.shared.gear.network;
    let receive = task.limits().file_receive;
    let asked = Asked {
        url: &source.url,
        saved: Some(&resumed.saved),
    };
    match network.open(asked, receive).await {
        Ok(incoming) => {
            let transfer = continued(source, resumed, incoming).await?;
            trace.ranges = Ranges::Fine;
            Ok(transfer)
        }
        Err(FetchFailure::NoSuchPart) => {
            resumed.partial.discard().await;
            Ok(None)
        }
        Err(failure) => {
            trace.ranges = ranges(failure);
            Err(Try::of(failure))
        }
    }
}

const fn ranges(failure: FetchFailure) -> Ranges {
    match failure {
        FetchFailure::Server | FetchFailure::Refused => Ranges::Refused,
        _ => Ranges::Unsaid,
    }
}

async fn continued(
    source: &Source,
    resumed: Resumed,
    incoming: Incoming,
) -> Result<Option<Transfer>, Try> {
    match resumed.saved.judge(&incoming.head) {
        Reply::Rest => Ok(Some(Transfer::rest(resumed, incoming))),
        Reply::Whole => replacing(source, resumed, incoming).await.map(Some),
        Reply::Other => {
            resumed.partial.discard().await;
            Ok(None)
        }
    }
}

/// One try: open the file, check the room, write a temporary file, check its length, and
/// only then give it its final name. A try that fails after the file was opened leaves no
/// file, or the bytes the next one goes on from: that is up to the value that holds it.
async fn attempt(
    task: &Task,
    source: &Source,
    (ask, trace): (Ask, &mut Trace),
) -> Result<ByteCount, Try> {
    let mut transfer = open(task, source, (ask, trace)).await?;
    let _reservation = reserve(task, transfer.missing(source))?;
    let mut partial = file_of(task, &mut transfer).await?;
    let written = copy(&mut transfer, &mut *partial, trace).await?;
    let whole = is_complete(written, transfer.total, source.size);
    if !whole || !is_longer(Some(written), transfer.least) {
        partial.discard().await;
        return Err(Try::Again(FetchFailure::Unknown));
    }
    finish(task, partial, source.name.clone()).await
}

/// Holds room back for the bytes that are missing, when the disk has it.
fn reserve(task: &Task, missing: Option<ByteCount>) -> Result<Reservation<'_>, Try> {
    let reservation = Reservation::take(&task.shared.reserved, missing);
    // The file is judged with what the transfers already running declared, so that four
    // chapters cannot each take the last of the room. A transfer's declared length stays
    // reserved while it writes, and the disk already shows its written bytes as used, so
    // the check is on the cautious side.
    let incoming = needed(missing, reservation.others());
    let room = has_room(task.shared.gear.sink.free(), Some(incoming), task.limits());
    room.then_some(reservation).ok_or(FULL)
}

/// The file to write: the one with the saved bytes, or a new one.
async fn file_of(task: &Task, transfer: &mut Transfer) -> Result<Box<dyn Partial>, Try> {
    if let Some(partial) = transfer.partial.take() {
        return Ok(partial);
    }
    let version = transfer.version.as_ref();
    let made = match transfer.saved.take() {
        Some(saved) => saved.beside(version).await,
        None => task.shared.gear.sink.create(&task.chapter, version).await,
    };
    made.map_err(Try::written)
}

/// Writes the body into the file, and counts what the file has then.
async fn copy(
    transfer: &mut Transfer,
    partial: &mut dyn Partial,
    trace: &mut Trace,
) -> Result<ByteCount, Try> {
    let mut written = transfer.from;
    while let Some(chunk) = transfer.body.next().await.map_err(Try::of)? {
        partial.write(&chunk).await.map_err(Try::written)?;
        let bytes = u64::try_from(chunk.len()).unwrap_or(u64::MAX);
        written = written.plus(ByteCount::new(bytes));
        trace.reached = transfer.version.as_ref().map_or(trace.reached, |_| written);
    }
    Ok(written)
}

/// Gives the file its final name in a task of its own, which goes on when the transfer is stopped:
/// what was handed to the disk cannot be taken back, and it can bring the directory of a chapter back
/// after a delete removed it (#864). So the end of it sweeps, and the run waits for it.
async fn finish(task: &Task, partial: Box<dyn Partial>, name: FileName) -> Result<ByteCount, Try> {
    let held = Arc::clone(&task.shared.finishing).read_owned().await;
    let (shared, chapter) = (Arc::clone(&task.shared), task.chapter.clone());
    let named = tokio::spawn(async move {
        let _held = held;
        let done = partial.finish(&name).await;
        shared.downloads.sweep_deleted(&chapter);
        done
    });
    let done = named.await.unwrap_or(Err(WriteFailure::Other));
    done.map_err(Try::written)
}

/// Bytes held back for a file in transfer; dropping it gives them back.
struct Reservation<'held> {
    held: &'held AtomicU64,
    bytes: u64,
    others: u64,
}

impl<'held> Reservation<'held> {
    fn take(held: &'held AtomicU64, incoming: Option<ByteCount>) -> Self {
        let bytes = incoming.map_or(0, ByteCount::get);
        let others = held.fetch_add(bytes, Ordering::SeqCst);
        Self {
            held,
            bytes,
            others,
        }
    }

    /// What the transfers that reserved before this one hold.
    const fn others(&self) -> ByteCount {
        ByteCount::new(self.others)
    }
}

impl Drop for Reservation<'_> {
    fn drop(&mut self) {
        self.held.fetch_sub(self.bytes, Ordering::SeqCst);
    }
}
