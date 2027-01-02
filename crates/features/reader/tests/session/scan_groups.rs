//! The groups an opened chapter is credited to (#956), online and from the download.

use gatuno_reader::application::Screen;
use gatuno_reader::domain::{LinkTarget, ScanGroup, Source, State as Shown};
use serde_json::{Value, json};

use super::common::{
    PNG, Rig, chapter, document_chapter, download, download_files, image_chapter, mount, rig, run,
    serve_once, settled, text_chapter,
};

fn credited(mut body: Value) -> Value {
    body["scanGroups"] = json!([
        {"id": "g2", "name": "Beta", "url": null},
        {"id": "g1", "name": "Alpha", "url": "https://alpha.example/team"},
        {"id": "g3", "name": "Gamma", "url": "intent://gamma.example#Intent;end"},
    ]);
    body
}

fn expected() -> Vec<ScanGroup> {
    let group = |name: &str, link: Option<&str>| ScanGroup {
        name: name.to_owned(),
        link: link.map(|url| LinkTarget::new(url).expect("a web address")),
    };
    vec![
        group("Beta", None),
        group("Alpha", Some("https://alpha.example/team")),
        group("Gamma", None),
    ]
}

/// The source and the groups of chapter `number` once it is open.
async fn opened(rig: &Rig, number: u32) -> (Source, Vec<ScanGroup>) {
    let screen = rig.reader.open(chapter(number), None);
    match settled(&screen).await {
        Shown::Loaded(found) => (found.source, found.scan_groups),
        other => panic!("chapter {number} did not open: {other:?}"),
    }
}

/// An image, a text and a document chapter, each credited to the same groups.
async fn mount_each_kind(rig: &Rig) {
    mount(rig, 1, &credited(image_chapter(1, 1))).await;
    mount(rig, 2, &credited(text_chapter(2, "plain", "Text"))).await;
    mount(rig, 3, &credited(document_chapter(3, "pdf", "three.pdf"))).await;
}

async fn each_kind_is_credited(rig: &Rig, source: Source) {
    for number in 1..=3 {
        let found = opened(rig, number).await;
        assert_eq!(found, (source, expected()), "chapter {number}");
    }
}

#[test]
fn a_chapter_of_each_kind_has_its_groups() {
    run(async {
        let rig = rig().await;
        mount_each_kind(&rig).await;
        each_kind_is_credited(&rig, Source::Online).await;
    });
}

#[test]
fn a_downloaded_chapter_of_each_kind_has_its_groups_offline() {
    run(async {
        let rig = rig().await;
        mount_each_kind(&rig).await;
        download(&rig, 1, 1).await;
        download_files(&rig, 2, &[]).await;
        download_files(&rig, 3, &[("document.pdf", PNG)]).await;
        let rig = rig.offline();
        each_kind_is_credited(&rig, Source::Downloaded).await;
    });
}

#[test]
fn a_reload_keeps_no_group_of_the_load_before() {
    run(async {
        let rig = rig().await;
        serve_once(&rig, 1, &credited(image_chapter(1, 1))).await;
        mount(&rig, 1, &image_chapter(1, 1)).await;
        let screen = rig.reader.open(chapter(1), None);
        assert_eq!(groups(&screen).await, expected());
        screen.retry();
        assert_eq!(groups(&screen).await, []);
    });
}

/// The groups of the chapter that is open on `screen`.
async fn groups(screen: &Screen) -> Vec<ScanGroup> {
    match settled(screen).await {
        Shown::Loaded(found) => found.scan_groups,
        other => panic!("the chapter did not open: {other:?}"),
    }
}
