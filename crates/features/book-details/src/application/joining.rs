//! The task that keeps the state true. It alone reads the stores and publishes: the commands,
//! the loads and the lookups change memory and wake it.

use std::sync::Arc;

use gatuno_content::Chapter;
use gatuno_core::{Ask as Attempt, ChapterId, ErrorCode, RequestScope};
use gatuno_downloads::Setting;
use gatuno_progress::{BookPosition, ChapterProgress, Scope};

use crate::application::loading::{self, Job};
use crate::application::shared::{Data, Shared, Shown, Wanted, locked};
use crate::domain::{
    Ask, Cause, ChapterRow, Decision, Details, DownloadAll, Evidence, Failure, Heading, Holding,
    Inputs, Link, Mode, Paging, Primary, Reads, Run, Said, Saved, Shelf, State, Tongues, Watcher,
    count_of, decide, grouped, heading, marked, offered, rows, shown,
};

pub(super) async fn keep(shared: Arc<Shared>) {
    // Both may wait for a store, so they are not read by the caller of `open`. The watcher is
    // made before the first load reads, so no change falls between the two.
    let request = shared.ports.desk.scope();
    let scope = Scope::new(&request);
    let mut wake = shared.ports.changes.watch(&shared.book);
    start(&shared, request);
    while join(&shared, &scope) {
        let cause = next_cause(&shared, &mut wake).await;
        take(&shared, cause);
    }
}

/// Lets the actions in, held to the session of the screen, and starts the first load.
fn start(shared: &Arc<Shared>, scope: RequestScope) {
    let mut inner = locked(&shared.inner);
    inner.scope = Some(scope);
    loading::launch(shared, &mut inner, Job::Book(Attempt::Saved));
    drop(inner);
}

/// What failed because the server was gone can succeed when it answers again, and what this device
/// answered in its place can be renewed.
fn take(shared: &Arc<Shared>, cause: Cause) {
    if cause == Cause::Reconnected {
        shared.update(Data::reconnected);
        loading::reconnected(shared);
    }
}

/// Waits for a change of the sources or of the data of the screen.
async fn next_cause(shared: &Shared, wake: &mut Watcher) -> Cause {
    tokio::select! {
        Some(cause) = wake.changed() => cause,
        () = shared.changed.notified() => Cause::Changed,
    }
}

/// Reads the sources and publishes the state, or ends the screen when the session changed.
/// Whether it goes on.
fn join(shared: &Shared, scope: &Scope) -> bool {
    let copy = copied(shared);
    let (state, ask) = view(shared, scope, &copy);
    // Checked after the reads: what was read for another session is not published.
    let standing = scope.is_current(&shared.ports.readings.scope());
    let mut inner = locked(&shared.inner);
    if !inner.is_open() {
        return false;
    }
    if standing {
        publish(shared, state);
        want(shared, ask, copy.data.round);
    } else {
        publish(
            shared,
            State::Failed(Failure::Code(ErrorCode::SessionEnded)),
        );
        inner.end();
    }
    drop(inner);
    standing
}

fn publish(shared: &Shared, next: State) {
    let changed = *shared.state.borrow() != next;
    if changed {
        shared.state.send_replace(next);
    }
}

fn want(shared: &Shared, ask: Ask, round: u64) {
    let next = Wanted { ask, round };
    shared.wanted.send_if_modified(|wanted| {
        let changed = *wanted != next;
        *wanted = next;
        changed
    });
}

/// What the join takes of the screen.
struct Copy {
    data: Data,
    /// Whether the whole book is being listed.
    whole: DownloadAll,
}

fn copied(shared: &Shared) -> Copy {
    let inner = locked(&shared.inner);
    let listing = inner.listing.as_ref();
    Copy {
        whole: listing.map_or(DownloadAll::Available, |_| DownloadAll::Listing),
        data: inner.data.clone(),
    }
}

fn view(shared: &Shared, scope: &Scope, copy: &Copy) -> (State, Ask) {
    match (&copy.data.book, copy.data.failure) {
        (Some(book), _) => {
            let (details, ask) = details(shared, scope, (copy, book));
            (State::Loaded(Box::new(details)), ask)
        }
        (None, Some(failure)) => (State::Failed(failure), Ask::Nothing),
        (None, None) => (State::Loading, Ask::Nothing),
    }
}

/// The languages of the chapters, with those of `chapters` it lacks, which are read from the
/// cache once and kept.
fn tongues_of<'data>(
    shared: &Shared,
    data: &Data,
    chapters: impl Iterator<Item = &'data ChapterId>,
) -> Arc<Tongues> {
    let library = &shared.ports.library;
    let found: Vec<Chapter> = chapters
        .filter(|each| !data.tongues.knows(each))
        .filter_map(|each| library.cached_chapter(each))
        .collect();
    if found.is_empty() {
        return Arc::clone(&data.tongues);
    }
    let mut inner = locked(&shared.inner);
    Arc::make_mut(&mut inner.data.tongues).learn(&found);
    Arc::clone(&inner.data.tongues)
}

/// How many chapters of the language listed are read, never a number that is too low: what the
/// server counted when the chapter read last is of it, else what a list that is whole shows.
fn read_in(data: &Data, reads: &Reads, (tongues, language): (&Tongues, &str)) -> Option<u32> {
    let reached = reads.position.as_ref();
    let counted = reached.filter(|position| {
        let last = position.chapter.as_ref();
        last.and_then(|each| each.language.as_deref()) == Some(language)
    });
    let shown = || is_whole(data).then(|| tongues.read_in(language, reads));
    counted.map(|position| position.read).or_else(shown)
}

/// What is read in the one language listed: its progress alone, and the count of its chapters in
/// place of the one of the language read last. With the total the count is of; none when what is
/// read of it is not known.
fn in_language(
    data: &Data,
    reads: Reads,
    (tongues, language, total): (&Tongues, &str, Option<u32>),
) -> (Reads, Option<u32>) {
    let read = read_in(data, &reads, (tongues, language));
    let count = read.zip(total);
    let chapter = reads.position.and_then(|each| each.chapter);
    let position = Some(BookPosition {
        chapter,
        chapters: count.map(|(_, all)| all),
        read: count.map_or(0, |(read, all)| read.min(all)),
    });
    let mut progress = reads.progress;
    progress.retain(|row| tongues.is_of(&row.chapter, language));
    let reads = Reads {
        progress,
        position,
        marks: reads.marks,
    };
    (reads, count.map(|(_, all)| all))
}

/// Whether every chapter of the languages listed is here.
fn is_whole(data: &Data) -> bool {
    data.list.paging == Paging::End && data.list.run() == Run::Unbroken
}

/// The chapters of one language: as the server counts them, else those of a list that is whole.
fn total_in(data: &Data, book: &Shown, language: &str) -> Option<u32> {
    let listed = || u32::try_from(data.list.chapters.len()).ok();
    let whole = || is_whole(data).then(listed).flatten();
    count_of(&book.info.per_language, language).or_else(whole)
}

/// The language the count is of, when it is named: the one listed, else the one read last of a
/// book in several, when its chapters are counted.
fn named(data: &Data, book: &Shown, reads: &Reads) -> Option<String> {
    let reached = || {
        let language = reads
            .position
            .as_ref()?
            .chapter
            .as_ref()?
            .language
            .as_ref()?;
        let counted = count_of(&book.info.per_language, language).is_some();
        (data.available.len() > 1 && counted).then(|| language.clone())
    };
    data.language.clone().or_else(reached)
}

/// What is read, downloaded and counted, of the languages listed.
struct Listed {
    reads: Reads,
    /// The downloads the summary counts.
    counted: Vec<Saved>,
    /// The chapters the summary is of.
    total: Option<u32>,
    /// The chapters "N of M read" is of; none when it is not shown.
    read_of: Option<u32>,
    /// The chapters read since the last one of the language listed whose language this device
    /// does not know: one of them can be the one to continue.
    unnamed: Vec<ChapterId>,
}

/// `tongues` with the chapter the server says was read last, when it says it is of `language`.
fn with_reached(mut tongues: Arc<Tongues>, reads: &Reads, language: &str) -> Arc<Tongues> {
    let reached = reads
        .position
        .as_ref()
        .and_then(|each| each.chapter.as_ref());
    let of_language = reached
        .filter(|each| each.language.as_deref() == Some(language) && !tongues.knows(&each.chapter));
    if let Some(last) = of_language {
        Arc::make_mut(&mut tongues).name(&last.chapter, language);
    }
    tongues
}

/// The chapters of the rows saved after the newest one of `language` whose language is not
/// known, in the order of their ids: a run of the sync that rewrites rows reorders them, and the
/// same chapters are one lookup, which is not made again once it failed.
fn unnamed(reads: &Reads, tongues: &Tongues, language: &str) -> Vec<ChapterId> {
    let newer = reads
        .progress
        .iter()
        .take_while(|row| !tongues.is_of(&row.chapter, language));
    let unknown = newer.filter(|row| !tongues.knows(&row.chapter));
    let mut chapters: Vec<ChapterId> = unknown.map(|row| row.chapter.clone()).collect();
    chapters.sort_unstable_by(|one, other| one.as_str().cmp(other.as_str()));
    chapters.dedup();
    chapters
}

/// The button waits while the chapter to continue can be one that is being looked up.
fn awaiting(
    data: &Data,
    unnamed: Vec<ChapterId>,
    (mut heading, ask): (Heading, Ask),
) -> (Heading, Ask) {
    let wanted = Ask::Languages(unnamed);
    let is_asked = matches!(&wanted, Ask::Languages(chapters) if !chapters.is_empty());
    if !is_asked || data.missed.contains_key(&wanted) {
        return (heading, ask);
    }
    heading.primary = Primary::Unavailable;
    heading.number = None;
    let loading = data.list.paging == Paging::Loading;
    (heading, if loading { Ask::Nothing } else { wanted })
}

/// The languages of the chapters downloaded and read, and of the one the server says was read
/// last.
fn tongues_for(
    shared: &Shared,
    data: &Data,
    (reads, downloads, language): (&Reads, &[Saved], &str),
) -> Arc<Tongues> {
    let recorded = downloads.iter().map(|each| &each.chapter);
    let saved = reads.progress.iter().map(|each| &each.chapter);
    let tongues = tongues_of(shared, data, recorded.chain(saved));
    with_reached(tongues, reads, language)
}

fn saved_in(downloads: &[Saved], tongues: &Tongues, language: &str) -> Vec<Saved> {
    let of_language = downloads
        .iter()
        .filter(|each| tongues.is_of(&each.chapter, language));
    of_language.cloned().collect()
}

fn listed(
    shared: &Shared,
    data: &Data,
    (book, all, downloads): (&Shown, Reads, &[Saved]),
) -> Listed {
    let Some(language) = data.language.as_deref() else {
        return Listed {
            reads: all,
            counted: downloads.to_vec(),
            total: book.info.chapter_count,
            read_of: book.info.chapter_count,
            unnamed: Vec::new(),
        };
    };
    let tongues = tongues_for(shared, data, (&all, downloads, language));
    let total = total_in(data, book, language);
    let unnamed = unnamed(&all, &tongues, language);
    let (reads, read_of) = in_language(data, all, (&tongues, language, total));
    Listed {
        counted: saved_in(downloads, &tongues, language),
        reads,
        total,
        read_of,
        unnamed,
    }
}

fn details(shared: &Shared, scope: &Scope, (copy, book): (&Copy, &Shown)) -> (Details, Ask) {
    let data = &copy.data;
    let all = shared.ports.readings.of_book(scope, &shared.book);
    let link = shared.ports.desk.link();
    let downloads = shown(shared.ports.desk.records(&shared.book), link);
    let listed = listed(shared, data, (book, all, &downloads));
    let decided = decision(shared, data, (&listed.reads, listed.read_of));
    let decided = awaiting(data, listed.unnamed, decided);
    let holding = Holding {
        records: &downloads,
        counted: &listed.counted,
        total: listed.total,
        said: said(copy, link, shared.ports.desk.automatic(&shared.book)),
    };
    let chapters = joined(data, &listed.reads, &downloads);
    let shelf = Shelf::of(&chapters, &holding);
    let mut details = detailed((data, book), (chapters, shelf), decided.0);
    details.read_language = named(data, book, &listed.reads);
    (details, decided.1)
}

/// The rows of the list, with the picked ones marked and the groups of the numbers.
fn joined(data: &Data, reads: &Reads, downloads: &[Saved]) -> Vec<ChapterRow> {
    let chapters = rows(&Inputs {
        chapters: &data.list.chapters,
        reads,
        downloads,
    });
    let chapters = match &data.picked {
        Some(picked) => marked(chapters, |each| picked.contains(each)),
        None => chapters,
    };
    grouped(chapters)
}

fn detailed(
    (data, book): (&Data, &Shown),
    (chapters, shelf): (Vec<ChapterRow>, Shelf),
    heading: Heading,
) -> Details {
    Details {
        book: book.info.clone(),
        book_source: book.source,
        order: data.order,
        languages: offered(&data.available, &book.info.per_language),
        language: data.language.clone(),
        // Set once what was read is known.
        read_language: None,
        chapters,
        chapters_source: data.list.source,
        paging: data.list.paging,
        primary: heading.primary,
        primary_number: heading.number,
        read: heading.read,
        shelf,
    }
}

fn said(copy: &Copy, link: Link, automatic: Setting) -> Said {
    let picked = copy.data.picked.as_ref();
    Said {
        mode: picked.map_or(Mode::Reading, |_| Mode::Selecting),
        download_all: match link {
            Link::Online => copy.whole,
            Link::Offline => DownloadAll::NeedsServer,
        },
        automatic,
        notice: copy.data.notice,
    }
}

/// The button and the count, and what to look up for the button: nothing while the first page,
/// which can say it, is on its way, and nothing that already failed.
fn decision(shared: &Shared, data: &Data, (reads, total): (&Reads, Option<u32>)) -> (Heading, Ask) {
    let cached = cached_near(shared, data, reads.progress.first());
    let evidence = Evidence {
        progress: &reads.progress,
        learned: &data.learned,
        listed: &data.list.chapters,
        run: data.list.run(),
        before: &data.before,
        cached: &cached,
    };
    let Decision { primary, mut ask } = decide(&evidence);
    if data.list.paging == Paging::Loading || data.missed.contains_key(&ask) {
        ask = Ask::Nothing;
    }
    (heading(&evidence, (reads, total), primary), ask)
}

/// What the cache holds of the chapter read last and of the one after it.
fn cached_near(shared: &Shared, data: &Data, last: Option<&ChapterProgress>) -> Vec<Chapter> {
    let library = &shared.ports.library;
    let Some(row) = last else {
        return Vec::new();
    };
    let own = library.cached_chapter(&row.chapter);
    let kept = own
        .as_ref()
        .and_then(|each| each.neighbours.as_ref())
        .and_then(|each| each.next.as_ref());
    let next = data
        .learned
        .next_of(&row.chapter)
        .or(kept)
        .and_then(|each| library.cached_chapter(each));
    own.into_iter().chain(next).collect()
}
