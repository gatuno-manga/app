//! Accounts that share chapters the server keeps replacing (#983), in random orders: download,
//! cut, resume, retry, delete and a full disk. After every step each finished download opens with
//! its own bytes, no file is without a record, and the sizes add up.
//!
//! A download that has finished files is resumed with the version it has them of: a resumed
//! download that mixes two versions is #951.

#![cfg(test)]

pub mod common;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use gatuno_content::{Chapter, ChapterContent, ChapterKind, DocumentFormat, Manifest, PageImage};
use gatuno_content::{CoverMetadata, ServerRead, TextFormat};
use gatuno_core::ChapterId;
use gatuno_downloads::{AlreadyRunning, Drained, Engine, Planned};
use gatuno_downloads::{
    ByteCount, DiskSink, Downloaded, Link, Manifests, Opened, Partial, PortFuture, Reading, Record,
    Request, Resumed, Scopes, Selection, Sink, Snapshot, Source, State, StoreFailure,
    StoredManifests, Unplanned, Version, WriteFailure, sources_of,
};
use gatuno_testkit::HttpMock;
use tokio::task::JoinHandle;

use common::fakes::Switch;
use common::raw::{self, Gate, Raw, Step};
use common::rig::{Rig, Setup, on_runtime, rig};
use common::{AKIRA, Users, book, chapter, user};

const SEEDS: u64 = 40;
const STEPS: u32 = 40;
/// Each name a record has, with the length when the file is finished.
type Named = HashMap<PathBuf, Option<u64>>;

const CHAPTERS: u32 = 3;
const VERSIONS: u32 = 3;

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The numbers of one run, from its seed (xorshift).
struct Dice(u64);

impl Dice {
    fn below(&mut self, bound: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let rest = self.0.checked_rem(u64::from(bound)).expect("a bound");
        u32::try_from(rest).expect("small")
    }
}

/// The files of chapter `number` in `version`, as paths and bytes. Chapter 1 is images, 2 a
/// document, 3 a text. Some paths are shared between versions, and some bytes differ with the
/// same length.
fn files_of(number: u32, version: u32) -> Vec<(&'static str, &'static [u8])> {
    match (number, version) {
        (1, 0) => vec![
            ("/a.webp", b"aaaa"),
            ("/b.webp", b"bbbbb"),
            ("/c.webp", b"cc"),
        ],
        (1, 1) => vec![("/a.webp", b"aaaa"), ("/d.webp", b"ddddd")],
        (1, _) => vec![("/tall.webp", b"tttttttttt")],
        (2, 0) => vec![("/d0.pdf", b"%PDF-one")],
        (2, 1) => vec![("/d1.pdf", b"%PDF-two")],
        (2, _) => vec![("/d2.epub", b"PK\x03\x04three")],
        _ => Vec::new(),
    }
}

/// How the server answers the file it is told to spoil.
#[derive(Debug, Clone)]
enum Spoiled {
    /// The body stops short of its length.
    Cut,
    /// It stops half way until the gate opens.
    Held(Arc<Gate>),
}

#[derive(Debug, Default)]
struct Answers {
    versions: HashMap<u32, u32>,
    sized: HashSet<(u32, u32)>,
    spoiled: Option<(&'static str, Spoiled)>,
    /// The version each owner's record of a chapter was planned with.
    planned: HashMap<(String, u32), u32>,
}

/// The server: what each chapter holds now, and the manifests of it.
#[derive(Debug)]
struct Server {
    raw: Raw,
    answers: Arc<Mutex<Answers>>,
    users: Arc<Users>,
}

fn answer_of(answers: &Mutex<Answers>, (path, bytes): (&str, &[u8])) -> Vec<Step> {
    let spoiled = locked(answers).spoiled.clone();
    match spoiled.filter(|(target, _)| *target == path) {
        Some((_, Spoiled::Cut)) => raw::declared(bytes.len(), "", &bytes[..1]),
        Some((_, Spoiled::Held(gate))) => raw::paused(&bytes[..1], &bytes[1..], &gate),
        None => raw::whole(bytes),
    }
}

/// Every file of every version, at its path.
fn serve_all(server: &Server) {
    let versions = (1..=CHAPTERS).flat_map(|number| (0..VERSIONS).map(move |each| (number, each)));
    for file in versions.flat_map(|(number, each)| files_of(number, each)) {
        let answers = Arc::clone(&server.answers);
        let made = move |_: &str| answer_of(&answers, file);
        server.raw.serve_with(file.0, Arc::new(made));
    }
}

fn number_of(target: &ChapterId) -> u32 {
    let numbers = 1..=CHAPTERS;
    let found = numbers.into_iter().find(|each| chapter(*each) == *target);
    found.expect("a chapter of the run")
}

impl Server {
    fn start(users: Arc<Users>) -> Self {
        let server = Self {
            raw: Raw::start(),
            answers: Arc::default(),
            users,
        };
        serve_all(&server);
        server
    }

    fn version(&self, number: u32) -> u32 {
        locked(&self.answers)
            .versions
            .get(&number)
            .copied()
            .unwrap_or(0)
    }

    fn owner(&self) -> String {
        let user = self.users.current();
        user.user_id()
            .map_or_else(String::new, |account| account.as_str().to_owned())
    }

    fn content(&self, number: u32) -> ChapterContent {
        let version = self.version(number);
        let sized = sizes_of(&locked(&self.answers).sized, (number, version));
        let files = files_of(number, version);
        match (number, files.first()) {
            (1, _) => self.images(&files, sized),
            (2, Some((path, bytes))) => self.document((path, bytes), sized),
            _ => ChapterContent::Text {
                format: TextFormat::Plain,
                content: format!("text {version}"),
            },
        }
    }

    fn images(&self, files: &[(&str, &[u8])], sizes: Sizes) -> ChapterContent {
        let page = |(index, (path, bytes)): (u32, &(&str, &[u8]))| PageImage {
            index,
            url: self.raw.url(path),
            metadata: (sizes == Sizes::Stated).then(|| metadata(bytes.len())),
        };
        ChapterContent::Images {
            pages: (0..).zip(files).map(page).collect(),
        }
    }

    fn document(&self, (path, bytes): (&str, &[u8]), sizes: Sizes) -> ChapterContent {
        ChapterContent::Document {
            format: format_of(path),
            url: self.raw.url(path),
            size_bytes: (sizes == Sizes::Stated)
                .then(|| u64::try_from(bytes.len()).expect("length")),
        }
    }

    fn manifest(&self, number: u32) -> Manifest {
        let kinds = [ChapterKind::Image, ChapterKind::Document, ChapterKind::Text];
        let place = usize::try_from(number.saturating_sub(1)).expect("index");
        Manifest {
            chapter: Chapter {
                chapter_id: chapter(number),
                book_id: book(AKIRA),
                title: None,
                index: f64::from(number),
                language_code: "en".to_owned(),
                kind: kinds[place],
                status: None,
                neighbours: None,
                server_read: ServerRead::Unknown,
            },
            content: self.content(number),
            scan_groups: Vec::new(),
        }
    }

    fn plan_of(&self, target: &ChapterId) -> Planned {
        let number = number_of(target);
        let manifest = self.manifest(number);
        let key = (self.owner(), number);
        let version = self.version(number);
        locked(&self.answers).planned.insert(key, version);
        Planned {
            sources: sources_of(&manifest).expect("sources"),
            snapshot: Some(Snapshot::of(&manifest)),
        }
    }
}

/// Whether a manifest states the sizes of its files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sizes {
    Stated,
    Left,
}

fn sizes_of(stated: &HashSet<(u32, u32)>, version: (u32, u32)) -> Sizes {
    if stated.contains(&version) {
        Sizes::Stated
    } else {
        Sizes::Left
    }
}

fn format_of(path: &str) -> DocumentFormat {
    let extension = path.rsplit('.').next().unwrap_or_default();
    DocumentFormat::from_name(extension).expect("a document")
}

fn metadata(length: usize) -> CoverMetadata {
    CoverMetadata {
        width: 1,
        height: 1,
        size_bytes: Some(u64::try_from(length).expect("length")),
        mime_type: None,
        blur_hash: None,
        dominant_color: None,
        p_hash: None,
        entropy: None,
        format_origin: None,
    }
}

#[derive(Debug, Clone)]
struct Planner(Arc<Server>);

impl Planner {
    async fn planned(&self, target: &ChapterId) -> Result<Planned, Unplanned> {
        std::future::ready(Ok(self.0.plan_of(target))).await
    }
}

impl Manifests for Planner {
    fn plan<'port>(
        &'port self,
        target: &'port ChapterId,
        _: Duration,
    ) -> PortFuture<'port, Result<Planned, Unplanned>> {
        Box::pin(self.planned(target))
    }
}

impl StoredManifests for Planner {
    fn get(&self, target: &ChapterId) -> Result<Option<Manifest>, StoreFailure> {
        Ok(Some(self.0.manifest(number_of(target))))
    }
}

/// A disk with room for `room` more files.
#[derive(Debug)]
struct Disk {
    inner: DiskSink,
    room: AtomicU32,
}

impl Disk {
    fn take(&self) -> Result<(), WriteFailure> {
        let less = |room: u32| room.checked_sub(1);
        let taken = self
            .room
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, less);
        taken.map(drop).map_err(|_| WriteFailure::Full)
    }

    async fn open(
        &self,
        target: &ChapterId,
        version: Option<&Version>,
    ) -> Result<Box<dyn Partial>, WriteFailure> {
        self.take()?;
        self.inner.create(target, version).await
    }
}

impl Sink for Disk {
    fn saved<'port>(
        &'port self,
        target: &'port ChapterId,
        source: &'port Source,
    ) -> PortFuture<'port, Option<Resumed>> {
        self.inner.saved(target, source)
    }

    fn create<'port>(
        &'port self,
        target: &'port ChapterId,
        version: Option<&'port Version>,
    ) -> PortFuture<'port, Result<Box<dyn Partial>, WriteFailure>> {
        Box::pin(self.open(target, version))
    }

    fn settled(&self) -> PortFuture<'_, ()> {
        self.inner.settled()
    }

    fn free(&self) -> Option<ByteCount> {
        self.inner.free()
    }
}

async fn drained(engine: Arc<Engine>) -> Result<(), AlreadyRunning> {
    engine.drain().await.map(drop)
}

/// Until the run waits at the gate, or ends without coming to it.
async fn wait_for(gate: &Gate, run: &JoinHandle<Result<(), AlreadyRunning>>) {
    while !gate.reached() && !run.is_finished() {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

/// What interrupts one run of the queue.
#[derive(Debug, Clone, Copy)]
enum Mishap {
    None,
    Full(u32),
    Cut(u32),
    /// The request made while a file is on its way.
    While(Request, u32),
}

/// The path of one file of the chapter; none for a text.
fn path_at(number: u32, (version, place): (u32, u32)) -> Option<&'static str> {
    let files = files_of(number, version);
    let count = u32::try_from(files.len()).expect("count").max(1);
    let index = usize::try_from(place.checked_rem(count)?).expect("index");
    files.get(index).map(|file| file.0)
}

fn asked_by(choice: u32) -> Request {
    match choice % 3 {
        0 => Request::Download,
        1 => Request::Resume,
        _ => Request::Retry,
    }
}

struct World {
    rig: Rig,
    server: Arc<Server>,
    users: Arc<Users>,
    disk: Arc<Disk>,
    accounts: u32,
    account: u32,
    log: Vec<String>,
}

/// Account 0 is the guest.
fn sign_in(users: &Users, account: u32) {
    match char::from_digit(account, 10).filter(|_| account > 0) {
        Some(tail) => users.sign_in(&user(tail)),
        None => users.sign_out(),
    }
}

/// The manifests of some versions state the sizes of their files.
fn state_some_sizes(server: &Server, dice: &mut Dice) {
    let versions = (1..=CHAPTERS).flat_map(|number| (0..VERSIONS).map(move |each| (number, each)));
    let stated: Vec<_> = versions.filter(|_| dice.below(2) == 0).collect();
    locked(&server.answers).sized.extend(stated);
}

fn world(api: &HttpMock, dice: &mut Dice) -> World {
    let users = Users::guest();
    let server = Arc::new(Server::start(Arc::clone(&users)));
    state_some_sizes(&server, dice);
    let directory = tempfile::tempdir().expect("directory");
    let disk = Arc::new(Disk {
        inner: DiskSink::new(directory.path().to_path_buf()),
        room: AtomicU32::new(u32::MAX),
    });
    built(
        api,
        (server, users, disk),
        (directory, dice.below(2).saturating_add(2)),
    )
}

fn built(
    api: &HttpMock,
    (server, users, disk): (Arc<Server>, Arc<Users>, Arc<Disk>),
    (directory, accounts): (tempfile::TempDir, u32),
) -> World {
    let mut setup = Setup::on(&api.uri());
    setup.users = Some(Arc::clone(&users));
    setup.manifests = Some(Arc::new(Planner(Arc::clone(&server))));
    setup.sink = Some(Arc::<Disk>::clone(&disk));
    setup.reach = Some(Switch::new(Link::Reachable));
    setup.before = Some(common::rig::Before {
        database: common::store(),
        library: common::Library::new(2),
        directory,
    });
    let rig = rig(setup);
    let every: Vec<_> = (1..=CHAPTERS).map(chapter).collect();
    rig.library.shelve(&book(AKIRA), &every);
    World {
        rig,
        server,
        users,
        disk,
        accounts,
        account: 0,
        log: Vec::new(),
    }
}

impl World {
    fn record(&self, number: u32) -> Option<Record> {
        self.rig.downloads.record(&chapter(number)).expect("record")
    }

    /// The server goes back to the version this owner's record has files of (see #951).
    fn keep_the_version_of(&self, number: u32) {
        let record = self.record(number);
        let begun = record.is_some_and(|each| each.files.iter().any(|file| file.length.is_some()));
        let mut answers = locked(&self.server.answers);
        let key = (self.server.owner(), number);
        let had = answers.planned.get(&key).copied().filter(|_| begun);
        answers
            .versions
            .extend(had.map(|version| (number, version)));
    }

    async fn ask(&self, asked: Request, number: u32) {
        let selection = Selection::Chapters(vec![chapter(number)]);
        let done = self.rig.downloads.apply(asked, &selection).await;
        done.expect("request");
    }

    /// Makes the request and runs the queue, with the mishap.
    async fn run(&self, (asked, number): (Request, u32), mishap: Mishap) {
        self.keep_the_version_of(number);
        self.ask(asked, number).await;
        self.run_with(number, mishap).await;
    }

    async fn run_with(&self, number: u32, mishap: Mishap) {
        let version = self.server.version(number);
        let path = |place| path_at(number, (version, place));
        match mishap {
            Mishap::None => self.drain().await,
            Mishap::Full(room) => self.drain_with_room(room).await,
            Mishap::Cut(place) => self.drain_spoiled(path(place), Spoiled::Cut).await,
            Mishap::While(asked, place) => self.drain_held(path(place), (asked, number)).await,
        }
    }

    async fn drain(&self) {
        let ended = tokio::time::timeout(Duration::from_secs(20), self.rig.drain()).await;
        let how = ended.expect("the run ends").expect("one run");
        assert_eq!(how, Drained::Idle, "{:?}", self.log);
    }

    async fn drain_with_room(&self, room: u32) {
        self.disk.room.store(room, Ordering::SeqCst);
        self.drain().await;
        self.disk.room.store(u32::MAX, Ordering::SeqCst);
    }

    fn spoil(&self, spoiled: Option<(&'static str, Spoiled)>) {
        locked(&self.server.answers).spoiled = spoiled;
    }

    async fn drain_spoiled(&self, path: Option<&'static str>, how: Spoiled) {
        self.spoil(path.map(|each| (each, how)));
        self.drain().await;
        self.spoil(None);
    }

    /// Runs the queue and makes `meanwhile` while the file at `path` is half way.
    async fn drain_held(&self, path: Option<&'static str>, meanwhile: (Request, u32)) {
        let gate = Gate::new();
        self.spoil(path.map(|each| (each, Spoiled::Held(Arc::clone(&gate)))));
        let run = tokio::spawn(drained(Arc::clone(&self.rig.engine)));
        wait_for(&gate, &run).await;
        self.ask(meanwhile.0, meanwhile.1).await;
        gate.open();
        self.spoil(None);
        let ended = tokio::time::timeout(Duration::from_secs(20), run).await;
        ended
            .expect("the run ends")
            .expect("joined")
            .expect("one run");
    }

    async fn step(&mut self, dice: &mut Dice) {
        let number = dice.below(CHAPTERS).saturating_add(1);
        match dice.below(8) {
            0 => self.switch(dice.below(self.accounts)),
            1 => self.replace(number, dice.below(VERSIONS)),
            2 => self.delete(number).await,
            choice => self.fetch((asked_by(choice), number), dice).await,
        }
    }

    fn switch(&mut self, account: u32) {
        self.account = account;
        sign_in(&self.users, account);
        self.log.push(format!("account {account}"));
    }

    fn replace(&mut self, number: u32, version: u32) {
        locked(&self.server.answers)
            .versions
            .insert(number, version);
        self.log
            .push(format!("chapter {number} is version {version}"));
    }

    async fn delete(&mut self, number: u32) {
        self.log.push(format!("delete {number}"));
        self.ask(Request::Delete, number).await;
    }

    async fn fetch(&mut self, asked: (Request, u32), dice: &mut Dice) {
        let place = dice.below(3);
        let mishap = match dice.below(8) {
            0 => Mishap::Full(place),
            1 => Mishap::Cut(place),
            2 => Mishap::While(Request::Pause, place),
            3 => Mishap::While(Request::Delete, place),
            _ => Mishap::None,
        };
        self.log.push(format!("{asked:?} {mishap:?}"));
        self.run(asked, mishap).await;
    }
}

/// Every rule of the module, over every account.
fn check(world: &World, finished: &mut HashSet<(u32, u32)>) {
    let mut named = Named::new();
    let accounts = 0..world.accounts;
    let keys = accounts.flat_map(|account| (1..=CHAPTERS).map(move |number| (account, number)));
    for key in keys {
        check_record(world, key, (finished, &mut named));
    }
    sign_in(&world.users, world.account);
    check_disk(world, &named);
}

fn check_record(
    world: &World,
    key: (u32, u32),
    (finished, named): (&mut HashSet<(u32, u32)>, &mut Named),
) {
    sign_in(&world.users, key.0);
    let record = world.record(key.1);
    let done = record
        .as_ref()
        .is_some_and(|each| each.state == State::Done);
    let lost = record.is_some() && !done && finished.contains(&key);
    assert!(!lost, "no longer done: {:?}", world.log);
    finished.remove(&key);
    finished.extend(done.then_some(key));
    if let Some(record) = record {
        check_files(world, (key.1, &record), named);
        check_opened(world, key.1, &record);
    }
}

/// Every finished file of a record has the bytes of the version it was planned with.
fn check_files(world: &World, (number, record): (u32, &Record), named: &mut Named) {
    let version = planned_of(world, number);
    let expected = version
        .map(|each| files_of(number, each))
        .unwrap_or_default();
    for (position, file) in record.files.iter().enumerate() {
        let path = world.rig.file(number, file.name.as_str());
        let bytes = file
            .length
            .map(|_| std::fs::read(&path).unwrap_or_default());
        let wrong = bytes.is_some_and(|found| found != expected[position].1);
        assert!(!wrong, "{path:?}: {:?}", world.log);
        let length = file.length.map(ByteCount::get);
        let kept = named.entry(path).or_default();
        *kept = length.or(*kept);
    }
}

fn planned_of(world: &World, number: u32) -> Option<u32> {
    let key = (world.server.owner(), number);
    locked(&world.server.answers).planned.get(&key).copied()
}

/// A finished download opens, with the text of its own version.
fn check_opened(world: &World, number: u32, record: &Record) {
    if record.state != State::Done {
        return;
    }
    let stored = Arc::new(Planner(Arc::clone(&world.server)));
    let reading = Reading::new(Arc::clone(&world.rig.downloads), stored);
    let opened = reading.open(&chapter(number)).expect("open");
    let found = ready(opened, &world.log);
    assert_eq!(found.files().len(), record.files.len(), "{:?}", world.log);
    let expected = planned_of(world, number).map(|each| format!("text {each}"));
    let text = text_of(&found.manifest().content);
    assert!(
        text.is_none_or(|text| Some(text) == expected.as_deref()),
        "{:?}",
        world.log
    );
}

fn ready(opened: Opened, log: &[String]) -> Box<Downloaded> {
    match opened {
        Opened::Ready(found) => found,
        other => panic!("a finished download did not open: {other:?} {log:?}"),
    }
}

fn text_of(content: &ChapterContent) -> Option<&str> {
    match content {
        ChapterContent::Text { content, .. } => Some(content),
        _ => None,
    }
}

/// Every file on the disk is under a name of a record, and every finished one has the length of
/// its record. A file with no length is of a download that is not done: a pause can land between
/// the rename and the write of the length.
fn check_disk(world: &World, named: &Named) {
    let mut found = HashMap::new();
    for number in 1..=CHAPTERS {
        walk(&world.rig.file(number, ""), &mut found);
    }
    let nobody = found
        .iter()
        .find(|(path, size)| !is_recorded(named, path, **size));
    assert_eq!(nobody, None, "a file of nobody: {:?}", world.log);
    let finished = named.iter().filter(|(_, size)| size.is_some());
    let gone: Vec<_> = finished
        .filter(|(path, _)| !found.contains_key(*path))
        .collect();
    assert!(gone.is_empty(), "{gone:?} are gone: {:?}", world.log);
}

fn is_recorded(named: &Named, path: &Path, size: u64) -> bool {
    let recorded = named.get(path);
    recorded.is_some_and(|stated| stated.is_none_or(|each| each == size))
}

fn walk(directory: &Path, found: &mut HashMap<PathBuf, u64>) {
    let entries = std::fs::read_dir(directory);
    for entry in entries.into_iter().flatten().flatten() {
        visit(&entry, found);
    }
}

fn visit(entry: &std::fs::DirEntry, found: &mut HashMap<PathBuf, u64>) {
    let data = entry.metadata().expect("metadata");
    if data.is_dir() {
        walk(&entry.path(), found);
    } else {
        found.insert(entry.path(), data.len());
    }
}

async fn play(api: &HttpMock, seed: u64) {
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut world = world(api, &mut dice);
    world.log.push(format!("seed {seed}"));
    let mut finished = HashSet::new();
    for _ in 0..STEPS {
        world.step(&mut dice).await;
        check(&world, &mut finished);
    }
}

async fn play_all(api: &HttpMock) {
    for seed in 0..SEEDS {
        play(api, seed).await;
    }
}

#[test]
fn random_downloads_of_replaced_chapters_keep_every_copy_whole() {
    on_runtime(async {
        let api = HttpMock::start().await;
        play_all(&api).await;
    });
}
