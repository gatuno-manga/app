//! The devices and the server of one randomised sequence, and what is checked of them.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard};

use gatuno_progress::{ChapterRef, Elsewhere, RowState, SyncState};

use super::common::{book, image};
use super::device::{Device, Reader, Stored, listen};
use super::model::{CHAPTERS, FILLERS, Readers, Refusal, Route, Row, Server, chapter_of, delete};
use super::ops::Step;
use super::server::{Api, Fault, locked};

/// The devices over one server.
#[derive(Debug)]
pub struct World {
    /// The server.
    pub server: Arc<Mutex<Server>>,
    /// The devices.
    pub devices: Vec<Device>,
    /// The marks made, by (device, user, chapter).
    marked: BTreeSet<(usize, usize, u32)>,
}

impl World {
    /// `count` devices and an empty server.
    #[must_use]
    pub fn new(count: usize, readers: Readers) -> Self {
        let server = Server {
            readers,
            ..Server::default()
        };
        Self {
            server: Arc::new(Mutex::new(server)),
            devices: (0..count).map(|_| Device::new()).collect(),
            marked: BTreeSet::new(),
        }
    }

    fn server(&self) -> MutexGuard<'_, Server> {
        locked(&self.server)
    }

    fn api(&self, device: usize, faults: &[Fault]) -> Api {
        let held = &self.devices[device];
        Api {
            server: Arc::clone(&self.server),
            device,
            faults: Mutex::new(faults.iter().copied().collect()),
            progress: held.progress.clone(),
            switch: Arc::clone(&held.switch),
            database: Arc::clone(&held.database),
            died: Mutex::default(),
        }
    }

    fn keeps(&self, (device, user, number): (usize, usize, u32), page: u32) -> bool {
        let row = self.devices[device].own(user, chapter_of(number).as_str());
        row.is_some_and(|(kept, sync, _)| kept == page && sync == "unsynced")
    }

    fn each_row(&self) -> Vec<(usize, usize, u32)> {
        let devices = 0..self.devices.len();
        let users = devices.flat_map(|device| [(device, 1), (device, 2)]);
        users
            .flat_map(|(device, user)| (0..CHAPTERS).map(move |number| (device, user, number)))
            .collect()
    }
}

/// Does one operation, then checks that no move was lost by it.
///
/// # Panics
/// When the store fails.
pub async fn apply(world: &mut World, step: &Step) {
    match step {
        Step::Sync(device, faults) => sync(world, *device, (faults, &[])).await,
        Step::Twice(device, one, other) => sync(world, *device, (one, other)).await,
        Step::Move(device, page) => moves(world, *device, *page).await,
        Step::Finish(device) => finish(world, *device).await,
        Step::Seen(device, page) => seen(world, *device, *page).await,
        Step::Open(device, chapter) => open(world, *device, *chapter),
        Step::Sign(device, user) => world.devices[*device].sign(*user),
        Step::Close(device) => world.devices[*device].reader = None,
        Step::Restart(device) => world.devices[*device].restart(),
        Step::Mark(device, chapter) => mark(world, *device, *chapter),
        Step::Bulk(device) => bulk(world, *device),
        Step::Server(what) => change(world, *what),
    }
    check_loss(world, step);
}

fn change(world: &World, change: Change) {
    let mut server = world.server();
    match change {
        Change::Delete(chapter) => delete(&mut server, (1, chapter)),
        Change::Missing(chapter) => gone(&mut server, chapter),
        Change::Invalid(chapter) => {
            server.invalid.insert(chapter);
        }
        Change::Refuse(chapter, refusal) => {
            server.refusals.insert(chapter, refusal);
        }
        Change::Route(route) => server.route = route,
    }
}

/// A page the user of `device` chose.
fn choose(world: &World, device: usize, (chapter, page): (u32, u32)) {
    let user = world.devices[device].user;
    let mut server = world.server();
    server.chosen.insert((user, chapter, page));
    server.unsent.insert((device, user, chapter), page);
}

fn open(world: &mut World, device: usize, chapter: u32) {
    let held = &mut world.devices[device];
    held.reader = None;
    let scope = held.progress.scope();
    let follows = locked(&world.server).readers == Readers::Follow;
    let opening = follows.then(|| held.progress.follow(&scope, &chapter_of(chapter)));
    let user = held.user;
    let opened = held
        .progress
        .open(&scope, &image((chapter, 10, 0)))
        .expect("open");
    let row = held.progress.progress(scope.user(), &chapter_of(chapter));
    let page = row.expect("row").map_or(0, |row| row.page);
    held.reader = Some(Reader {
        chapter,
        user,
        page,
        opening,
        news: None,
    });
    if opened.is_some() {
        choose(world, device, (chapter, 0));
    }
}

/// The reader turns to `page`, having looked at what it was told first on an even one.
async fn moves(world: &mut World, device: usize, page: u32) {
    if page.is_multiple_of(2) {
        seen(world, device, page).await;
    }
    let held = &mut world.devices[device];
    let user = held.user;
    let reader = held.reader.as_mut().filter(|reader| reader.user == user);
    let Some(reader) = reader.filter(|reader| reader.page != page) else {
        return;
    };
    reader.page = page;
    let chapter = reader.chapter;
    let scope = held.progress.scope();
    let saved = held.progress.save(&scope, &image((chapter, 10, page)));
    // A move made while the reader had something to see is not kept.
    let kept = saved.expect("save");
    if kept.page == page && kept.sync == SyncState::Unsynced {
        choose(world, device, (chapter, page));
    }
}

async fn finish(world: &mut World, device: usize) {
    let open = world.devices[device]
        .reader
        .as_ref()
        .map(|each| each.chapter);
    if let Some(chapter) = open {
        moves(world, device, 9).await;
        mark(world, device, chapter);
    }
}

/// The reader looks: on an even page it goes where it was told.
async fn seen(world: &mut World, device: usize, page: u32) {
    let held = &mut world.devices[device];
    if let Some(reader) = held.reader.as_mut() {
        look(reader, page).await;
    }
}

fn mark(world: &mut World, device: usize, chapter: u32) {
    let held = &world.devices[device];
    let marked = ChapterRef {
        book: book(1),
        chapter: chapter_of(chapter),
    };
    let scope = held.progress.scope();
    held.progress.mark_read(&scope, &marked).expect("mark");
    world.marked.insert((device, held.user, chapter));
}

/// More rows than one request takes.
fn bulk(world: &World, device: usize) {
    let held = &world.devices[device];
    let scope = held.progress.scope();
    for number in 0..501 {
        let mut each = image((1, 10, 2));
        each.target.chapter = chapter_of(FILLERS.saturating_add(number));
        held.progress.save(&scope, &each).expect("save");
    }
}

/// A run, or two at once.
async fn sync(world: &mut World, device: usize, (one, other): (&[Fault], &[Fault])) {
    let adopting = adopting(world, device);
    let api = world.api(device, one);
    let second = world.api(device, other);
    let held = &world.devices[device];
    let (first_run, second_run) = (held.progress.begin(), held.progress.begin());
    if other.is_empty() {
        let _ = first_run.sync(&api).await;
    } else {
        let _ = tokio::join!(first_run.sync(&api), second_run.sync(&second));
    }
    drop((first_run, second_run));
    adopted(world, device, &adopting);
    ended(world, device, [&api, &second]);
}

/// What follows a run: a process that died starts again, a session that ended is a guest's.
fn ended(world: &mut World, device: usize, apis: [&Api; 2]) {
    let died = apis
        .iter()
        .any(|api| api.died.lock().expect("lock").is_some());
    let held = &mut world.devices[device];
    if died {
        held.restart();
    }
    let now = held.progress.scope();
    if now.user().is_guest() && held.user != 0 {
        held.sign(0);
    }
}

/// The chapters of the guest that a pull of the signed-in user would give them.
fn adopting(world: &World, device: usize) -> Vec<u32> {
    let held = &world.devices[device];
    let user = held.user;
    let has = |owner: usize, number: u32| held.own(owner, chapter_of(number).as_str()).is_some();
    let found: Vec<u32> = (0..CHAPTERS)
        .filter(|number| user != 0 && has(0, *number) && !has(user, *number))
        .collect();
    let mut server = world.server();
    let moved: Vec<(u32, u32)> = found
        .iter()
        .filter_map(|number| Some((*number, *server.unsent.get(&(device, 0, *number))?)))
        .collect();
    for (number, page) in moved {
        server.unsent.insert((device, user, number), page);
    }
    drop(server);
    found
}

/// Forgets the moves that adoption gave up, as it should (d51): a guest's row that is gone, and
/// the move given to the account where it turned out to have a row of its own.
fn adopted(world: &World, device: usize, adopting: &[u32]) {
    let user = world.devices[device].user;
    if user == 0 {
        return;
    }
    for number in 0..CHAPTERS {
        forget_adoption(world, (device, user, number), adopting);
    }
}

fn forget_adoption(world: &World, (device, user, number): (usize, usize, u32), given: &[u32]) {
    let guest = world.devices[device].own(0, chapter_of(number).as_str());
    let mut server = locked(&world.server);
    if guest.is_none() {
        server.unsent.remove(&(device, 0, number));
    }
    let taken = guest.is_some() || server.rows.contains_key(&(user, number));
    let page = server.unsent.get(&(device, user, number)).copied();
    let gone = page.is_some_and(|page| !world.keeps((device, user, number), page));
    if given.contains(&number) && taken && gone {
        server.unsent.remove(&(device, user, number));
    }
}

/// The latest move no request carried is still stored and waits.
fn check_loss(world: &World, step: &Step) {
    let mut server = locked(&world.server);
    for (device, held) in world.devices.iter().enumerate() {
        let had = held.had().into_iter().map(|stamp| (device, stamp));
        server.had.extend(had);
    }
    let lost: Vec<(usize, usize, u32)> = server
        .unsent
        .iter()
        .filter(|(key, page)| !world.keeps(**key, **page))
        .map(|(key, _)| *key)
        .filter(|(_, _, number)| !server.missing.contains(number))
        .collect();
    for key in lost {
        server.unsent.remove(&key);
        let found = format!("lost move after {step:?}: device, user, chapter {key:?}");
        server.violations.insert(found);
    }
}

/// Everything goes right from now on, and every device syncs both users until it is quiet.
pub async fn settle(world: &mut World) {
    {
        let mut server = world.server();
        server.invalid.clear();
        server.refusals.clear();
    }
    world.devices.iter_mut().for_each(Device::restart);
    for _ in 0..4 {
        round(world).await;
    }
    let carried = world.server().carried;
    round(world).await;
    if world.server().carried != carried {
        let found = "something is sent for ever".to_owned();
        world.server().violations.insert(found);
    }
    check_agreement(world);
    check_marks(world);
}

async fn round(world: &mut World) {
    for device in 0..world.devices.len() {
        sync_as(world, device, 1).await;
        sync_as(world, device, 2).await;
    }
}

/// Every device has of every chapter what the server has.
fn check_agreement(world: &World) {
    let mut found = Vec::new();
    for (device, user, number) in world.each_row() {
        let local = world.devices[device].own(user, chapter_of(number).as_str());
        let server = world.server();
        let stored = server.rows.get(&(user, number));
        let live = stored.filter(|row| row.state == RowState::Live);
        let wanted = live.map(as_stored);
        let differs = local != wanted && !server.missing.contains(&number);
        let what =
            format!("device {device} user {user} chapter {number}: {local:?} is not {wanted:?}");
        drop(server);
        found.extend(differs.then_some(what));
    }
    world.server().violations.extend(found);
}

/// Every mark of an account reached it, unless the server refused it.
fn check_marks(world: &World) {
    let mut server = locked(&world.server);
    let lost: Vec<String> = world
        .marked
        .iter()
        .filter(|(_, user, number)| *user != 0 && !server.missing.contains(number))
        .filter(|(_, user, number)| !server.refused.contains(&(*user, *number)))
        .filter(|(_, user, number)| !server.marks.contains(&(*user, *number)))
        .map(|mark| format!("lost mark: device, user, chapter {mark:?}"))
        .collect();
    server.violations.extend(lost);
}

/// The server's row as a device that agrees with it stores it.
fn as_stored(row: &Row) -> Stored {
    let completion = row.completion.name().to_owned();
    (row.page, "synced".to_owned(), completion)
}

async fn sync_as(world: &mut World, device: usize, user: usize) {
    world.devices[device].sign(user);
    sync(world, device, (&[], &[])).await;
}

/// Takes what was told, and says it was seen.
async fn look(reader: &mut Reader, page: u32) {
    listen(reader).await;
    if let Some(Elsewhere::Row { page: told, .. }) = reader.news.take() {
        let follows = (page.is_multiple_of(4)).then_some(told);
        reader.page = follows.unwrap_or(reader.page);
    }
    if let Some(opening) = reader.opening.as_mut() {
        opening.seen();
    }
}

/// A chapter is deleted: its rows go with it.
fn gone(server: &mut Server, chapter: u32) {
    server.missing.insert(chapter);
    server.rows.retain(|(_, number), _| *number != chapter);
}

/// What an administrator or another client does to the server.
#[derive(Debug, Clone, Copy)]
pub enum Change {
    /// The progress of a chapter of the first user is deleted.
    Delete(u32),
    /// The chapter is deleted.
    Missing(u32),
    /// Its row is refused as invalid from now on.
    Invalid(u32),
    /// Its mark is refused from now on.
    Refuse(u32, Refusal),
    /// The batch route comes or goes.
    Route(Route),
}
