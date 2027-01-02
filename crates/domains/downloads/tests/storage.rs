//! The disk side of the transfer: the temporary name and the rename, the sweeps of the
//! reconcile, and the pure rules the transfer follows.

#![cfg(test)]

pub mod common;

use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gatuno_content::{
    Chapter, ChapterContent, ChapterKind, DocumentFormat, ImageMetadata, Manifest, PageImage,
    ServerRead, TextFormat, Unfinished,
};
use gatuno_downloads::{
    ByteCount, Coding, DiskSink, Event, Head, Limits, MIN_FREE, Partial, PlanFailure, Portion,
    RESUMABLE, Reply, Saved, Sink, Source, Span, Validator, Version, has_room, is_complete, needed,
    sources_of,
};

use common::rig::{on_runtime, temporaries_in};
use common::{AKIRA, book, chapter, name, shelved, write_file};

#[test]
fn a_file_has_its_final_name_only_after_finish_and_a_dropped_one_leaves_nothing() {
    on_runtime(async {
        let directory = tempfile::tempdir().expect("directory");
        let sink = DiskSink::new(directory.path().to_path_buf());
        let mut partial = sink.create(&chapter(1), None).await.expect("create");
        partial.write(b"abc").await.expect("write");
        assert_eq!(temporaries_in(directory.path()).len(), 1);
        assert!(!directory.path().join(chapter(1).as_str()).exists());
        let length = partial
            .finish(&name("pages/0001.webp"))
            .await
            .expect("finish");
        assert_eq!(length, ByteCount::new(3));
        assert!(temporaries_in(directory.path()).is_empty());
        let target = directory
            .path()
            .join(chapter(1).as_str())
            .join("pages/0001.webp");
        assert_eq!(std::fs::read(target).expect("file"), b"abc");
        let stopped = sink.create(&chapter(1), None).await.expect("create");
        assert_eq!(temporaries_in(directory.path()).len(), 1);
        drop(stopped);
        sink.settled().await;
        assert!(temporaries_in(directory.path()).is_empty());
    });
}

#[test]
fn the_disk_says_how_much_is_free_even_before_the_directory_exists() {
    let directory = tempfile::tempdir().expect("directory");
    let sink = DiskSink::new(directory.path().join("not/made/yet"));
    assert!(sink.free().is_some());
}

#[test]
fn the_reconcile_deletes_temporary_files_and_unlisted_chapters_before_it_compares() {
    let fixture = shelved();
    let root = fixture.directory.path();
    write_file(&root.join(".partial").join("x-1.part"), 5);
    write_file(&root.join(chapter(9).as_str()).join("pages/0001.webp"), 5);
    write_file(&root.join("not-a-chapter").join("keep.txt"), 5);
    fixture.queue(&[1]);
    fixture.report(1, Event::Started);
    fixture.store_files(1, &[("pages/0001.webp", 10)]);
    fixture.downloads.reconcile().expect("reconcile");
    assert!(temporaries_in(root).is_empty());
    assert!(!root.join(chapter(9).as_str()).exists());
    assert!(root.join("not-a-chapter").exists());
    assert!(fixture.path(&chapter(1), &name("pages/0001.webp")).exists());
}

#[test]
fn a_chapter_whose_files_have_no_length_cannot_be_done_and_counts_for_nothing() {
    let fixture = shelved();
    fixture.queue(&[1]);
    fixture.report(1, Event::Started);
    fixture
        .downloads
        .plan(&chapter(1), vec![name("pages/0001.webp")])
        .expect("plan");
    assert!(
        fixture
            .downloads
            .report(&chapter(1), Event::Finished)
            .is_err()
    );
    let totals = fixture.downloads.totals().expect("totals");
    assert_eq!((totals.chapters, totals.size), (0, ByteCount::default()));
    assert_eq!(
        fixture.downloads.totals_of(&book(AKIRA)).expect("totals"),
        totals
    );
}

#[test]
fn a_body_is_whole_when_it_equals_the_length_and_the_size_it_is_checked_against() {
    let (five, six) = (ByteCount::new(5), ByteCount::new(6));
    assert!(is_complete(five, None, None));
    assert!(is_complete(five, Some(five), None));
    assert!(is_complete(five, None, Some(five)));
    assert!(is_complete(five, Some(five), Some(five)));
    assert!(!is_complete(five, Some(six), None));
    assert!(!is_complete(five, None, Some(six)));
    assert!(!is_complete(five, Some(five), Some(six)));
}

#[test]
fn a_file_fits_when_the_free_space_after_it_reaches_the_limit() {
    let limits = Limits::default();
    let limit = MIN_FREE.get();
    let free = |bytes: u64| Some(ByteCount::new(bytes));
    assert!(has_room(free(limit), None, &limits));
    assert!(!has_room(free(limit.saturating_sub(1)), None, &limits));
    assert!(has_room(
        free(limit + 1000),
        Some(ByteCount::new(1000)),
        &limits
    ));
    assert!(!has_room(
        free(limit + 999),
        Some(ByteCount::new(1000)),
        &limits
    ));
    assert!(has_room(None, Some(ByteCount::new(u64::MAX)), &limits));
    assert_eq!(MIN_FREE, ByteCount::new(209_715_200));
}

/// The other tests shorten the waits; these are the ones of the app (`DOWN-C12`).
#[test]
fn the_limits_of_the_app_are_those_of_the_parity_row() {
    let limits = Limits::default();
    assert_eq!((limits.running, limits.planning), (4, 4));
    assert_eq!((limits.manifest_retries, limits.file_tries), (3, 3));
    assert_eq!(limits.manifest_receive, Duration::from_secs(30));
    assert_eq!(limits.min_free, MIN_FREE);
}

fn chapter_of(content: ChapterContent) -> Manifest {
    let neighbours = None;
    Manifest {
        chapter: Chapter {
            chapter_id: chapter(1),
            book_id: book(AKIRA),
            title: None,
            index: 1.0,
            language_code: "pt-BR".to_owned(),
            kind: ChapterKind::Image,
            status: None,
            neighbours,
            server_read: ServerRead::Unknown,
        },
        content,
        scan_groups: Vec::new(),
    }
}

fn page(index: u32, url: &str, size: Option<u64>) -> PageImage {
    let metadata = size.map(|bytes| ImageMetadata {
        width: 1,
        height: 1,
        size_bytes: Some(bytes),
        mime_type: None,
        blur_hash: None,
        dominant_color: None,
        p_hash: None,
        entropy: None,
        format_origin: None,
    });
    PageImage {
        index,
        url: url.to_owned(),
        metadata,
    }
}

fn names(manifest: &Manifest) -> Vec<String> {
    let found = sources_of(manifest).expect("sources");
    found
        .iter()
        .map(|each| each.name.as_str().to_owned())
        .collect()
}

#[test]
fn pages_are_numbered_in_order_with_the_extension_of_their_address() {
    let pages = vec![
        page(0, "https://cdn.example/a/p1.WEBP?x=1", Some(10)),
        page(1, "/s3/b/page", None),
    ];
    let manifest = chapter_of(ChapterContent::Images { pages });
    assert_eq!(names(&manifest), vec!["pages/0001.webp", "pages/0002.img"]);
    let sizes: Vec<_> = sources_of(&manifest)
        .expect("sources")
        .iter()
        .map(|each| each.size)
        .collect();
    assert_eq!(sizes, vec![Some(ByteCount::new(10)), None]);
}

#[test]
fn a_document_is_one_file_and_a_text_chapter_has_none() {
    let document = ChapterContent::Document {
        format: DocumentFormat::Pdf,
        url: "https://cdn.example/v".to_owned(),
        size_bytes: Some(4),
    };
    assert_eq!(names(&chapter_of(document)), vec!["document.pdf"]);
    let text = ChapterContent::Text {
        format: TextFormat::Plain,
        content: "hi".to_owned(),
    };
    assert_eq!(names(&chapter_of(text)), Vec::<String>::new());
}

#[test]
fn a_chapter_with_nothing_to_download_is_not_found() {
    let empty = chapter_of(ChapterContent::Images { pages: Vec::new() });
    let busy = chapter_of(ChapterContent::NotReady(Unfinished::Processing));
    let bare = ChapterContent::Document {
        format: DocumentFormat::Epub,
        url: String::new(),
        size_bytes: None,
    };
    for manifest in [empty, busy, chapter_of(bare)] {
        assert_eq!(sources_of(&manifest), Err(PlanFailure::NotFound));
    }
}

#[test]
fn a_file_of_unknown_length_still_counts_the_transfers_running() {
    let limits = Limits::default();
    let others = ByteCount::new(100);
    assert_eq!(needed(None, others), others);
    assert_eq!(needed(Some(ByteCount::new(5)), others), ByteCount::new(105));
    let free = Some(ByteCount::new(limits.min_free.get().saturating_add(99)));
    assert!(!has_room(free, Some(needed(None, others)), &limits));
}

const DOCUMENT: &str = "document.pdf";
const HALF: u64 = 700_000;

fn document() -> Source {
    Source {
        name: name(DOCUMENT),
        url: "https://files.example/a.pdf".to_owned(),
        size: None,
    }
}

fn version() -> Version {
    Version {
        name: name(DOCUMENT),
        url: document().url,
        validator: Validator::Tag("\"one\"".to_owned()),
        total: RESUMABLE.plus(RESUMABLE),
    }
}

async fn half_written(sink: &DiskSink, number: u32) -> Box<dyn Partial> {
    let made = sink.create(&chapter(number), Some(&version())).await;
    let mut partial = made.expect("create");
    partial.write(&vec![7; 700_000]).await.expect("write");
    partial
}

/// The length a next transfer of `chapter(1)` goes on from.
async fn left(sink: &DiskSink) -> Option<u64> {
    let found = sink.saved(&chapter(1), &document()).await?;
    Some(found.saved.length.get())
}

fn temporary(root: &Path, extension: &str) -> PathBuf {
    let name = format!("{}.{extension}", chapter(1).as_str());
    root.join(".partial").join(name)
}

/// The bytes on the disk are of the length and more, and not the ones that were written: only what
/// was noted after its sync counts, and the next bytes go right after it.
#[test]
fn bytes_that_were_not_synced_are_not_gone_on_from() {
    on_runtime(async {
        let directory = tempfile::tempdir().expect("directory");
        let sink = DiskSink::new(directory.path().to_path_buf());
        drop(half_written(&sink, 1).await);
        sink.settled().await;
        let path = temporary(directory.path(), "part");
        let mut bytes = std::fs::read(&path).expect("read");
        bytes.resize(3_000_000, 0);
        std::fs::write(&path, bytes).expect("written");
        let found = sink.saved(&chapter(1), &document()).await.expect("saved");
        assert_eq!(found.saved.length, ByteCount::new(HALF));
        let mut partial = found.partial;
        partial.write(b"end").await.expect("write");
        let length = partial.finish(&name(DOCUMENT)).await.expect("finish");
        assert_eq!(length, ByteCount::new(HALF + 3));
        let target = directory.path().join(chapter(1).as_str()).join(DOCUMENT);
        let stored = std::fs::read(target).expect("file");
        assert!(stored.ends_with(b"\x07end"));
        assert!(!temporary(directory.path(), "json").exists());
    });
}

/// The note says more than there is: the file is not the one it was made for.
#[test]
fn a_file_shorter_than_its_note_is_not_gone_on_from() {
    on_runtime(async {
        let directory = tempfile::tempdir().expect("directory");
        let sink = DiskSink::new(directory.path().to_path_buf());
        drop(half_written(&sink, 1).await);
        sink.settled().await;
        std::fs::write(temporary(directory.path(), "part"), [7; 100]).expect("written");
        assert_eq!(left(&sink).await, None);
    });
}

#[test]
fn a_note_that_was_cut_off_makes_the_bytes_useless() {
    on_runtime(async {
        let directory = tempfile::tempdir().expect("directory");
        let sink = DiskSink::new(directory.path().to_path_buf());
        drop(half_written(&sink, 1).await);
        sink.settled().await;
        let path = temporary(directory.path(), "json");
        std::fs::write(path, b"{\"name\":").expect("note");
        assert_eq!(left(&sink).await, None);
        assert!(temporaries_in(directory.path()).is_empty());
    });
}

/// A new file of 200,000 bytes beside the 700,000 saved ones.
async fn beside(sink: &DiskSink) -> Box<dyn Partial> {
    let saved = sink.saved(&chapter(1), &document()).await.expect("saved");
    let made = saved.partial.beside(Some(&version())).await;
    let mut partial = made.expect("beside");
    partial.write(&vec![8; 200_000]).await.expect("write");
    partial
}

/// A process killed while there are two files: the note names the one that counts.
#[test]
fn a_crash_between_the_two_files_leaves_the_one_the_note_names() {
    let fixture = shelved();
    let root = fixture.directory.path().to_path_buf();
    fixture.queue(&[1]);
    on_runtime(async {
        let sink = DiskSink::new(root.clone());
        drop(half_written(&sink, 1).await);
        std::mem::forget(beside(&sink).await);
        assert_eq!(temporaries_in(&root).len(), 3);
        fixture.downloads.reconcile().expect("reconcile");
        assert_eq!(temporaries_in(&root).len(), 2);
        assert_eq!(left(&DiskSink::new(root.clone())).await, Some(HALF));
    });
}

/// The same with the new file in the place of the old one, which was not deleted yet.
#[test]
fn a_crash_after_the_new_file_took_the_place_leaves_the_new_one() {
    let fixture = shelved();
    let root = fixture.directory.path().to_path_buf();
    fixture.queue(&[1]);
    on_runtime(async {
        let sink = DiskSink::new(root.clone());
        drop(half_written(&sink, 1).await);
        sink.settled().await;
        let old = std::fs::read(temporary(&root, "part")).expect("read");
        let mut partial = beside(&sink).await;
        partial.write(&vec![8; 600_000]).await.expect("write");
        std::mem::forget(partial);
        assert!(!temporary(&root, "part").exists());
        std::fs::write(temporary(&root, "part"), old).expect("written");
        fixture.downloads.reconcile().expect("reconcile");
        assert!(!temporary(&root, "part").exists());
        let kept = std::fs::read(temporary(&root, "next")).expect("the new file");
        assert_eq!(left(&DiskSink::new(root.clone())).await, Some(800_000));
        assert!(kept.iter().all(|byte| *byte == 8));
    });
}

/// Whether `work` does not end while the disk has all the time it needs.
async fn waits(work: impl Future<Output: Send> + Unpin) -> bool {
    let early = tokio::time::timeout(Duration::from_millis(300), work).await;
    early.is_err()
}

#[test]
fn a_transfer_goes_on_only_when_the_one_that_has_the_file_let_go() {
    on_runtime(async {
        let directory = tempfile::tempdir().expect("directory");
        let sink = DiskSink::new(directory.path().to_path_buf());
        let first = half_written(&sink, 1).await;
        // Another chapter waits for nobody.
        let other = half_written(&sink, 2).await;
        let mut next = Box::pin(left(&sink));
        assert!(waits(&mut next).await);
        drop(first);
        assert_eq!(next.await, Some(HALF));
        other.discard().await;
    });
}

#[test]
fn a_new_file_is_made_only_when_the_transfer_that_has_the_last_one_let_go() {
    on_runtime(async {
        let directory = tempfile::tempdir().expect("directory");
        let sink = DiskSink::new(directory.path().to_path_buf());
        let mut first = half_written(&sink, 1).await;
        let ident = chapter(1);
        let mut next = sink.create(&ident, None);
        assert!(waits(&mut next).await);
        first
            .write(b"more")
            .await
            .expect("the file is still its own");
        first.finish(&name("first.bin")).await.expect("finish");
        let mut second = next.await.expect("create");
        second.write(b"second").await.expect("write");
        let length = second.finish(&name("second.bin")).await;
        assert_eq!(length, Ok(ByteCount::new(6)));
    });
}

/// Chapter 1 is paused, 2 is done, 3 has no record; each has bytes saved.
#[test]
fn the_reconcile_keeps_the_saved_bytes_of_the_chapters_that_want_them() {
    let fixture = shelved();
    let root = fixture.directory.path().to_path_buf();
    fixture.queue(&[1, 2]);
    fixture.report(2, Event::Started);
    fixture.store_files(2, &[("pages/0001.webp", 10)]);
    fixture.report(2, Event::Finished);
    on_runtime(async {
        let sink = DiskSink::new(root.clone());
        drop(half_written(&sink, 1).await);
        drop(half_written(&sink, 2).await);
        drop(half_written(&sink, 3).await);
    });
    let old = format!("{}-1.part", chapter(1).as_str());
    write_file(&root.join(".partial").join(old), 5);
    assert_eq!(temporaries_in(&root).len(), 7);
    fixture.downloads.reconcile().expect("reconcile");
    let left = temporaries_in(&root);
    let own = |path: &PathBuf| path.to_string_lossy().contains(chapter(1).as_str());
    assert!(left.len() == 2 && left.iter().all(own), "{left:?}");
}

fn head(portion: Portion) -> Head {
    Head {
        declared: None,
        portion,
        validator: Some(version().validator),
        coding: Coding::Identity,
        media: None,
    }
}

const fn span(first: u64, last: u64, total: u64) -> Portion {
    Portion::Span(Span { first, last, total })
}

fn judged(head: &Head) -> Reply {
    let saved = Saved {
        version: version(),
        length: ByteCount::new(HALF),
    };
    saved.judge(head)
}

#[test]
fn only_the_exact_rest_of_the_same_version_goes_on() {
    let total = version().total.get();
    let rest = head(span(HALF, total - 1, total));
    assert_eq!(judged(&rest), Reply::Rest);
    assert_eq!(judged(&head(Portion::Whole)), Reply::Whole);
    let shorter = Head {
        declared: Some(ByteCount::new(5)),
        ..rest.clone()
    };
    let unnamed = Head {
        validator: None,
        ..rest
    };
    let others = [
        head(Portion::Unknown),
        head(span(0, total - 1, total)),
        head(span(HALF, total - 2, total)),
        head(span(HALF, total - 1, total + 1)),
        shorter,
        unnamed,
    ];
    assert!(others.iter().all(|each| judged(each) == Reply::Other));
}

#[test]
fn a_content_range_is_read_only_when_it_names_the_part_and_the_total() {
    let expected = Span {
        first: 5,
        last: 9,
        total: 10,
    };
    assert_eq!(Span::parse("bytes 5-9/10"), Some(expected));
    let unclear = [
        "bytes 5-9/*",
        "bytes */10",
        "items 5-9/10",
        "bytes 5-/10",
        "",
    ];
    assert!(unclear.iter().all(|text| Span::parse(text).is_none()));
}
