//! The disk side of the transfer: the temporary name and the rename, the sweeps of the
//! reconcile, and the pure rules the transfer follows.

#![cfg(test)]

pub mod common;

use std::time::Duration;

use gatuno_content::{
    Chapter, ChapterContent, ChapterKind, DocumentFormat, ImageMetadata, Manifest, PageImage,
    TextFormat, Unfinished,
};
use gatuno_downloads::{
    ByteCount, DiskSink, Event, Limits, MIN_FREE, PlanFailure, Sink, has_room, is_complete, needed,
    sources_of,
};

use common::rig::{on_runtime, temporaries_in};
use common::{AKIRA, book, chapter, name, shelved, write_file};

#[test]
fn a_file_has_its_final_name_only_after_finish_and_a_dropped_one_leaves_nothing() {
    on_runtime(async {
        let directory = tempfile::tempdir().expect("directory");
        let sink = DiskSink::new(directory.path().to_path_buf());
        let mut partial = sink.create(&chapter(1)).await.expect("create");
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
        let stopped = sink.create(&chapter(1)).await.expect("create");
        assert_eq!(temporaries_in(directory.path()).len(), 1);
        drop(stopped);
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
        },
        content,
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
