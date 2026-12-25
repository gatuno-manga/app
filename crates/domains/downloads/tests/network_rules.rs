//! The network rule of each book type (`DOWN-C13`, `DOWN-G3`, `DOWN-G4`): the real `preferences`
//! on a temporary directory, the real `device` the shell feeds, the real `gatuno-http` over a
//! mock server.

#![cfg(test)]

pub mod common;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use gatuno_core::ChapterId;
use gatuno_device::NetworkKind;
use gatuno_downloads::{Bearer, Kinds, Link, Queued, State, Terms, Verdict, Waiting};
use gatuno_preferences::{BookType, DownloadNetwork, DownloadRules};
use gatuno_testkit::HttpMock;

use common::fakes::Switch;
use common::raw::{self, Gate, Raw};
use common::rig::{Rig, Setup, images, mount, on_runtime, rig, until};
use common::{AKIRA, book, chapter};

const TYPES: [BookType; 5] = [
    BookType::Manga,
    BookType::Manhwa,
    BookType::Manhua,
    BookType::Book,
    BookType::Other,
];
const RULES: [DownloadNetwork; 2] = [DownloadNetwork::WifiOnly, DownloadNetwork::WifiAndMobile];
const BEARERS: [Bearer; 3] = [Bearer::Unmetered, Bearer::Metered, Bearer::Absent];
const WAITING: State = State::Queued(Queued::Waiting(Waiting::UnmeteredNetwork));
const AWHILE: Duration = Duration::from_millis(250);

/// Every (book type, rule, network): 5 x 2 x 3 rows, read by index.
fn row(index: usize) -> (BookType, DownloadNetwork, Bearer) {
    (TYPES[index / 6], RULES[(index / 3) % 2], BEARERS[index % 3])
}

const fn expected(rule: DownloadNetwork, bearer: Bearer) -> Verdict {
    match (rule, bearer) {
        (DownloadNetwork::WifiOnly, Bearer::Metered) => Verdict::Hold,
        (DownloadNetwork::WifiOnly, Bearer::Absent) => Verdict::Undecided,
        _ => Verdict::Allow,
    }
}

#[test]
fn the_verdict_is_the_rule_of_the_type_over_the_kind_of_network() {
    for (book_type, rule, bearer) in (0..30).map(row) {
        let rules = DownloadRules::default().with(book_type, rule);
        let verdict = Terms { rules, bearer }.verdict(book_type);
        assert_eq!(
            verdict,
            expected(rule, bearer),
            "{book_type:?} {rule:?} {bearer:?}"
        );
    }
}

#[test]
fn a_rule_changes_the_verdict_of_its_own_type_only() {
    let rules = DownloadRules::default().with(BookType::Book, DownloadNetwork::WifiAndMobile);
    let terms = Terms {
        rules,
        bearer: Bearer::Metered,
    };
    assert_eq!(terms.verdict(BookType::Book), Verdict::Allow);
    assert_eq!(terms.verdict(BookType::Manga), Verdict::Hold);
}

/// The book type of each chapter by number; the rest are untyped.
#[derive(Debug, Default)]
struct Types(HashMap<String, BookType>);

impl Types {
    fn of(chapters: &[(u32, BookType)]) -> Arc<Self> {
        let typed = chapters
            .iter()
            .map(|(number, kind)| (chapter(*number).as_str().to_owned(), *kind));
        Arc::new(Self(typed.collect()))
    }
}

impl Kinds for Types {
    fn book_type_of(&self, chapter: &ChapterId) -> BookType {
        self.0
            .get(chapter.as_str())
            .copied()
            .unwrap_or(BookType::Other)
    }
}

/// Chapter `number` of two pages, `/n-1.webp` and `/n-2.webp`, on the socket.
async fn mount_two(api: &HttpMock, raw: &Raw, number: u32) {
    let pages = [
        (raw.url(&format!("/{number}-1.webp")), None),
        (raw.url(&format!("/{number}-2.webp")), None),
    ];
    mount(api, number, &images(number, &book(AKIRA), &pages)).await;
}

fn serve_whole(raw: &Raw, numbers: &[u32]) {
    let paths = numbers
        .iter()
        .flat_map(|number| [format!("/{number}-1.webp"), format!("/{number}-2.webp")]);
    paths.for_each(|path| raw.serve(&path, vec![raw::whole(&[1; 4])]));
}

async fn fixture(numbers: &[u32]) -> (HttpMock, Raw) {
    let (api, raw) = (HttpMock::start().await, Raw::start());
    serve_whole(&raw, numbers);
    for number in numbers {
        mount_two(&api, &raw, *number).await;
    }
    (api, raw)
}

fn setup(api: &HttpMock, kinds: Arc<Types>, network: NetworkKind) -> Setup {
    let mut setup = Setup::on(&api.uri());
    setup.kinds = Some(kinds);
    setup.network_kind = network;
    setup
}

fn rule(rig: &Rig, book_type: BookType, network: DownloadNetwork) {
    rig.settings
        .set_download_rule(book_type, network)
        .expect("rule");
}

fn requested(raw: &Raw, numbers: &[u32]) -> usize {
    let paths = numbers
        .iter()
        .flat_map(|number| [format!("/{number}-1.webp"), format!("/{number}-2.webp")]);
    paths.map(|path| raw.hits(&path)).sum()
}

const FIVE: [u32; 5] = [1, 2, 3, 4, 5];

fn typed_five() -> Arc<Types> {
    let pairs: Vec<_> = FIVE.iter().copied().zip(TYPES).collect();
    Types::of(&pairs)
}

/// On mobile data with only `allowed` set to Wi-Fi and data, chapter `this` (of that type)
/// downloads and the other four wait without a request.
async fn each_type_alone() {
    for (allowed, this) in TYPES.into_iter().zip(FIVE) {
        only_one_goes(allowed, this).await;
    }
}

async fn only_one_goes(allowed: BookType, this: u32) {
    let (api, raw) = fixture(&FIVE).await;
    let rig = rig(setup(&api, typed_five(), NetworkKind::Metered));
    rule(&rig, allowed, DownloadNetwork::WifiAndMobile);
    rig.queue(&FIVE).await;
    let _engine = rig.start();
    until("the allowed type is done", || rig.is(this, State::Done)).await;
    tokio::time::sleep(AWHILE).await;
    let others = FIVE.iter().filter(|number| **number != this);
    for number in others {
        assert_eq!(rig.state(*number), Some(WAITING), "{allowed:?} {number}");
        assert_eq!(requested(&raw, &[*number]), 0);
    }
}

#[test]
fn on_mobile_data_only_the_types_that_allow_it_download_and_the_rest_wait() {
    on_runtime(each_type_alone());
}

#[test]
fn a_change_of_network_applies_without_a_restart_both_ways() {
    on_runtime(async {
        let (api, _raw) = fixture(&[1, 2]).await;
        let rig = rig(setup(&api, typed_five(), NetworkKind::Metered));
        rig.queue(&[1]).await;
        let _engine = rig.start();
        until("waiting", || rig.is(1, WAITING)).await;
        rig.device.set_network(NetworkKind::Unmetered);
        until("done", || rig.is(1, State::Done)).await;
        rig.device.set_network(NetworkKind::Metered);
        rig.queue(&[2]).await;
        until("waiting again", || rig.is(2, WAITING)).await;
    });
}

#[test]
fn a_rule_change_requeues_the_queued_files_of_the_type_at_once() {
    on_runtime(async {
        let (api, _raw) = fixture(&[1, 3]).await;
        let rig = rig(setup(&api, typed_five(), NetworkKind::Metered));
        rig.queue(&[1, 3]).await;
        let _engine = rig.start();
        until("both wait", || rig.is(1, WAITING) && rig.is(3, WAITING)).await;
        rule(&rig, BookType::Manga, DownloadNetwork::WifiAndMobile);
        until("manga is done", || rig.is(1, State::Done)).await;
        tokio::time::sleep(AWHILE).await;
        assert_eq!(rig.state(3), Some(WAITING));
        rule(&rig, BookType::Manga, DownloadNetwork::WifiOnly);
        rule(&rig, BookType::Manhua, DownloadNetwork::WifiAndMobile);
        until("manhua is done", || rig.is(3, State::Done)).await;
    });
}

#[test]
fn an_untyped_book_follows_the_rule_of_other() {
    on_runtime(async {
        let (api, _raw) = fixture(&[1]).await;
        let rig = rig(setup(&api, Types::of(&[]), NetworkKind::Metered));
        rule(&rig, BookType::Manga, DownloadNetwork::WifiAndMobile);
        rig.queue(&[1]).await;
        let _engine = rig.start();
        until("waiting", || rig.is(1, WAITING)).await;
        rule(&rig, BookType::Other, DownloadNetwork::WifiAndMobile);
        until("done", || rig.is(1, State::Done)).await;
    });
}

#[test]
fn with_the_server_out_of_reach_the_cause_is_the_connection_first() {
    on_runtime(async {
        let (api, _raw) = fixture(&[1]).await;
        let link = Switch::new(Link::Unreachable);
        let mut setup = setup(&api, typed_five(), NetworkKind::Metered);
        setup.reach = Some(link.clone());
        let rig = rig(setup);
        rig.queue(&[1]).await;
        let _engine = rig.start();
        let connection = State::Queued(Queued::Waiting(Waiting::Connection));
        until("waits for the connection", || rig.is(1, connection)).await;
        link.set(Link::Reachable);
        until("waits for the unmetered network", || rig.is(1, WAITING)).await;
    });
}

/// Chapter 1 whose first page stops mid-file on a gate; its second page is served whole.
async fn mid_first_file(network: NetworkKind) -> (HttpMock, Raw, Rig, Arc<Gate>) {
    let (api, raw) = fixture(&[1]).await;
    let gate = Gate::new();
    raw.serve("/1-1.webp", vec![raw::paused(b"fi", b"rst", &gate)]);
    let rig = rig(setup(&api, typed_five(), network));
    rule(&rig, BookType::Manga, DownloadNetwork::WifiAndMobile);
    rig.queue(&[1]).await;
    (api, raw, rig, gate)
}

#[test]
fn a_file_in_transfer_ends_and_the_next_one_holds_when_the_network_stops_satisfying_the_rule() {
    on_runtime(async {
        let (_api, raw, rig, gate) = mid_first_file(NetworkKind::Unmetered).await;
        rule(&rig, BookType::Manga, DownloadNetwork::WifiOnly);
        let _engine = rig.start();
        until("mid-file", || gate.reached() && rig.is_writing()).await;
        rig.device.set_network(NetworkKind::Metered);
        tokio::time::sleep(AWHILE).await;
        assert!(rig.is_writing(), "the file in transfer is left to end");
        gate.open();
        until("held", || rig.is(1, WAITING)).await;
        assert_eq!(raw.hits("/1-2.webp"), 0);
        assert!(rig.file(1, "pages/0001.webp").exists());
        rig.device.set_network(NetworkKind::Unmetered);
        until("done", || rig.is(1, State::Done)).await;
        assert_eq!((raw.hits("/1-1.webp"), raw.hits("/1-2.webp")), (1, 1));
    });
}

#[test]
fn a_rule_changed_during_a_transfer_holds_the_files_not_yet_started() {
    on_runtime(async {
        let (_api, raw, rig, gate) = mid_first_file(NetworkKind::Metered).await;
        let _engine = rig.start();
        until("mid-file", || gate.reached() && rig.is_writing()).await;
        rule(&rig, BookType::Manga, DownloadNetwork::WifiOnly);
        gate.open();
        until("held", || rig.is(1, WAITING)).await;
        assert_eq!(raw.hits("/1-2.webp"), 0);
        rule(&rig, BookType::Manga, DownloadNetwork::WifiAndMobile);
        until("done", || rig.is(1, State::Done)).await;
    });
}

#[test]
fn a_running_chapter_goes_on_when_the_network_still_satisfies_the_rule() {
    on_runtime(async {
        let (_api, raw, rig, gate) = mid_first_file(NetworkKind::Unmetered).await;
        let _engine = rig.start();
        until("mid-file", || gate.reached() && rig.is_writing()).await;
        rig.device.set_network(NetworkKind::Metered);
        gate.open();
        until("done", || rig.is(1, State::Done)).await;
        assert_eq!(raw.hits("/1-2.webp"), 1);
    });
}

#[test]
fn a_retry_is_held_too_and_spends_no_try_and_fails_nothing() {
    on_runtime(async {
        let (api, raw) = fixture(&[1]).await;
        let gate = Gate::new();
        let cut = [raw::head(10, ""), b"abc".to_vec()].concat();
        let first = vec![raw::Step::Send(cut), raw::Step::Wait(Arc::clone(&gate))];
        raw.serve("/1-1.webp", vec![first, raw::whole(b"whole")]);
        let rig = rig(setup(&api, typed_five(), NetworkKind::Unmetered));
        rig.queue(&[1]).await;
        let _engine = rig.start();
        until("mid-file", || gate.reached()).await;
        rig.device.set_network(NetworkKind::Metered);
        gate.open();
        until("held", || rig.is(1, WAITING)).await;
        assert_eq!(raw.hits("/1-1.webp"), 1);
        rig.device.set_network(NetworkKind::Unmetered);
        until("done", || rig.is(1, State::Done)).await;
        assert_eq!(raw.hits("/1-1.webp"), 2);
    });
}
