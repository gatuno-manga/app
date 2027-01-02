//! The devices and the server of one randomised sequence, and what is checked of them.

use std::collections::BTreeSet;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use gatuno_progress::{ChapterRef, RowState, Save, Server as Link, Shown, Target};
use gatuno_reader::domain::FOLLOW_WINDOW;
use gatuno_testkit::time::sleep;

use super::common::{book, chapter};
use super::device::{Device, Open, Owed, Seen, Stored, key};
use super::model::{CHAPTERS, FILLERS, Row, Server, chapter_of, delete};
use super::ports::PAGES;
use super::server::locked;
use super::steps::{Change, Step};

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

/// Lets everything that is ready run, the blocking saves included.
async fn settled() {
    sleep(Duration::from_millis(1)).await;
}

impl World {
    /// `count` devices and an empty server.
    #[must_use]
    pub fn new(count: usize) -> Self {
        let server = Arc::new(Mutex::new(Server::default()));
        let devices = (0..count)
            .map(|number| Device::new(number, Arc::clone(&server)))
            .collect();
        Self {
            server,
            devices,
            marked: BTreeSet::new(),
        }
    }

    fn server(&self) -> MutexGuard<'_, Server> {
        locked(&self.server)
    }

    fn keeps(&self, (device, user, number): (usize, usize, u32), page: u32) -> bool {
        let row = self.devices[device].own(user, chapter_of(number).as_str());
        row.is_some_and(|(kept, sync, _)| kept == page && sync == "unsynced")
    }

    fn violation(&self, what: String) {
        self.server().violations.insert(what);
    }
}

/// What the user does.
async fn read(world: &mut World, step: &Step) {
    match step {
        Step::Sign(device, user) => sign(world, *device, *user).await,
        Step::Open(device, number) => open(world, *device, (*number, None)).await,
        Step::Restore(device) => restore(world, *device).await,
        Step::Move(device, page) => moves(world, *device, *page).await,
        Step::Scroll(device) => scroll(world, *device),
        Step::Finish(device) => finish(world, *device).await,
        Step::Leave(device, number) => leave(world, *device, *number).await,
        Step::Close(device) => world.devices[*device].close(),
        Step::Mark(device, number) => mark(world, *device, *number),
        Step::Bulk(device) => bulk(world, *device),
        _ => (),
    }
}

/// What happens to the user.
async fn happen(world: &mut World, step: &Step) {
    match step {
        Step::Wait(seconds) => idle(world, *seconds).await,
        Step::Faults(device, faults) => {
            locked(&world.devices[*device].line.faults).extend(faults);
        }
        Step::Restart(device) => world.devices[*device].restart(),
        Step::DiesOnNews(device) => {
            let death = &world.devices[*device].death;
            death.armed.store(true, Ordering::SeqCst);
        }
        Step::Background(device) => shown(world, *device, Shown::Background),
        Step::Foreground(device) => shown(world, *device, Shown::Foreground),
        Step::Reach(device, link) => reach(world, *device, *link),
        Step::Server(what) => change(world, *what),
        Step::LateReader(device, seconds) => {
            let death = &world.devices[*device].death;
            death.late.store(*seconds, Ordering::SeqCst);
        }
        _ => (),
    }
}

async fn idle(world: &World, seconds: u64) {
    sleep(Duration::from_secs(seconds)).await;
    // Longer than any run: what was left and not sent by now has no run to come.
    if seconds > 30 {
        for device in &world.devices {
            device.line.forget_left();
        }
    }
}

/// Does one operation, then checks what has to hold after each.
pub async fn apply(world: &mut World, step: &Step) {
    // A session that a request of the last step ended is a guest's before anything is done.
    bury(world);
    settled().await;
    match step {
        Step::Open(..)
        | Step::Restore(_)
        | Step::Move(..)
        | Step::Scroll(_)
        | Step::Finish(_)
        | Step::Leave(..)
        | Step::Close(_)
        | Step::Mark(..)
        | Step::Bulk(_)
        | Step::Sign(..) => read(world, step).await,
        _ => happen(world, step).await,
    }
    settled().await;
    check(world, step);
    bury(world);
    settled().await;
}

fn shown(world: &World, device: usize, app: Shown) {
    let values = &world.devices[device].line.switch.values;
    values.send_modify(|values| values.conditions.app = app);
}

fn reach(world: &World, device: usize, server: Link) {
    let values = &world.devices[device].line.switch.values;
    values.send_modify(|values| values.conditions.server = server);
    if server == Link::Unreachable {
        world.devices[device].line.forget_left();
    }
}

/// The processes that died start again, and a session that ended is a guest's.
fn bury(world: &mut World) {
    for device in &mut world.devices {
        let died = *locked(&device.line.died) || device.death.died.load(Ordering::SeqCst);
        if died {
            device.restart();
        }
        let scope = device.progress.scope();
        if scope.user().is_guest() && device.user != 0 {
            device.sign(0);
        }
    }
}

fn change(world: &World, change: Change) {
    let mut server = world.server();
    match change {
        Change::Delete(number) => delete(&mut server, (1, number)),
        Change::Missing(number) => {
            server.missing.insert(number);
            server.rows.retain(|(_, each), _| *each != number);
        }
        Change::Invalid(number) => {
            server.invalid.insert(number);
        }
        Change::Refuse(number, refusal) => {
            server.refusals.insert(number, refusal);
        }
        Change::Route(route) => server.route = route,
    }
}

/// A page the user of `device` chose.
fn choose(world: &World, (device, user): (usize, usize), (number, page): (u32, u32)) {
    let mut server = world.server();
    server.chosen.insert((user, number, page));
    server.unsent.insert((device, user, number), page);
}

/// The chapters of the guest that a pull of `user` would give them: their unsent moves are the
/// user's from then on.
fn adopting(world: &World, device: usize, user: usize) -> Vec<(u32, u32)> {
    let server = world.server();
    (0..CHAPTERS)
        .filter_map(|number| {
            let page = server.unsent.get(&(device, 0, number))?;
            (user != 0).then_some((number, *page))
        })
        .collect()
}

async fn sign(world: &mut World, device: usize, user: usize) {
    let moved = adopting(world, device, user);
    world.devices[device].sign(user);
    settled().await;
    // A guest's move is given to the account, or given up where it has a row of its own (d51).
    let mut gone = Vec::new();
    for (number, page) in moved {
        let guest = world.devices[device].own(0, chapter_of(number).as_str());
        if guest.is_none() {
            gone.push((number, page));
        }
    }
    let mut kept = Vec::new();
    for (number, page) in gone {
        if world.keeps((device, user, number), page) {
            kept.push((number, page));
        }
        world.server().unsent.remove(&(device, 0, number));
    }
    for (number, page) in kept {
        choose(world, (device, user), (number, page));
    }
}

/// The first opening of a chapter saves its first page, a page the user chose by opening. A
/// session that ends under the opening makes that page a guest's.
fn chose_first(world: &World, (_, user): (usize, usize), (number, page): (u32, Option<u32>)) {
    let first = page.unwrap_or(0);
    world.server().chosen.insert((user, number, first));
    world.server().chosen.insert((0, number, first));
}

/// Opens a chapter, and does what the shell does once it is shown.
async fn open(world: &mut World, device: usize, (number, page): (u32, Option<u32>)) {
    let user = world.devices[device].user;
    chose_first(world, (device, user), (number, page));
    world.devices[device].open(number, page);
    shown_once(world, device).await;
}

/// The shell reports the opening page of the chapter that was just opened.
async fn shown_once(world: &World, device: usize) {
    let held = &world.devices[device];
    let Some(open) = &held.open else {
        return;
    };
    let (number, user) = (open.chapter, held.user);
    // Read before the opening's save can run: the store is asked right after the spawn.
    let had = held.own(user, chapter_of(number).as_str()).is_some()
        || held.own(0, chapter_of(number).as_str()).is_some();
    settled().await;
    open.screen.flush().await;
    open.screen.page_visible(open.screen.current_page());
    let row = held.own(user, chapter_of(number).as_str());
    let first = row.filter(|(_, sync, _)| !had && sync == "unsynced");
    if let Some((page, _, _)) = first {
        world.server().chosen.insert((user, number, page));
    }
}

async fn restore(world: &mut World, device: usize) {
    let held = &world.devices[device];
    if let Some((number, page)) = held.left_at.filter(|_| held.open.is_none()) {
        open(world, device, (number, Some(page))).await;
    }
}

/// The reader turns to `page`.
async fn moves(world: &mut World, device: usize, page: u32) {
    let held = &world.devices[device];
    let Some(open) = &held.open else {
        return;
    };
    if open.screen.current_page() == page {
        return;
    }
    let (number, opener) = (open.chapter, open.user);
    held.moved();
    open.screen.page_visible(page);
    open.screen.flush().await;
    kept(world, device, (number, opener, page));
}

fn owe(world: &mut World, number: usize, chapter: u32) {
    let device = &mut world.devices[number];
    device.owed = Some(Owed {
        opening: device.openings,
        user: device.user,
        chapter,
    });
}

/// The move of `device` to `page` is stored, or was sent.
fn kept(world: &mut World, device: usize, (number, opener, page): (u32, usize, u32)) {
    let held = &world.devices[device];
    let user = held.user;
    let row = held.own(user, chapter_of(number).as_str());
    let stored = row.is_some_and(|(kept, sync, _)| kept == page && sync == "unsynced");
    let mut server = world.server();
    server.chosen.insert((opener, number, page));
    server.chosen.insert((user, number, page));
    server.chosen.insert((0, number, page));
    if stored {
        server.unsent.insert((device, user, number), page);
        return;
    }
    // A guest who signed in goes on only where the account has no row.
    let sent = server.pushed.contains(&(device, user, number, page));
    // Nothing is kept by a process that died as its reader was told.
    let dead = held.death.died.load(Ordering::SeqCst);
    if !sent && held.death.waiting.load(Ordering::SeqCst) > 0 {
        // Held: the reader saves where it is once it has seen what is on its way.
        server.unsent.remove(&(device, user, number));
        drop(server);
        owe(world, device, number);
        return;
    }
    if !sent && !dead && opener == user && !server.missing.contains(&number) {
        let found = format!("a move was not kept: device {device} chapter {number} page {page}");
        server.violations.insert(found);
    }
}

fn scroll(world: &World, device: usize) {
    let held = &world.devices[device];
    if let Some(open) = &held.open {
        held.moved();
        open.screen.scrolled();
    }
}

/// Next or Previous, and the opening page of the chapter that follows.
async fn leave(world: &mut World, device: usize, number: u32) {
    let user = world.devices[device].user;
    if world.devices[device].open.is_none() {
        return;
    }
    chose_first(world, (device, user), (number, None));
    let next = number.saturating_add(1) % CHAPTERS;
    chose_first(world, (device, user), (next, None));
    world.devices[device].leave(number);
    shown_once(world, device).await;
}

async fn finish(world: &mut World, device: usize) {
    moves(world, device, PAGES - 1).await;
    let held = &world.devices[device];
    let Some(open) = &held.open else {
        return;
    };
    held.moved();
    let (number, user) = (open.chapter, held.user);
    open.screen.mark_finished().await;
    let marked = held.progress.read_mark(&key(user), &chapter(number));
    if marked.ok().flatten().is_some() {
        world.marked.insert((device, user, number));
    }
}

fn mark(world: &mut World, device: usize, number: u32) {
    let held = &world.devices[device];
    let marked = ChapterRef {
        book: book(1),
        chapter: chapter_of(number),
    };
    let scope = held.progress.scope();
    held.progress.mark_read(&scope, &marked).expect("mark");
    world.marked.insert((device, held.user, number));
}

/// More rows than one request takes.
fn bulk(world: &World, device: usize) {
    let held = &world.devices[device];
    let scope = held.progress.scope();
    for number in 0..501 {
        let each = Save {
            target: Target {
                book: book(1),
                chapter: chapter_of(FILLERS.saturating_add(number)),
                kind: gatuno_content::ChapterKind::Image,
                total_pages: Some(PAGES),
            },
            page: 2,
            furthest: 2,
        };
        held.progress.save(&scope, &each).expect("save");
    }
}

/// The moves of one open chapter that break the rule.
fn jumps(world: &World, (number, open): (usize, &Open)) -> Vec<String> {
    let mut found = Vec::new();
    let seen = locked(&open.seen).clone();
    let mut shown = None;
    let mut moved = false;
    for each in seen {
        match (each, shown) {
            (Seen::Moved, _) => moved = true,
            (Seen::Page(_, first), None) => shown = Some(first),
            (Seen::Page(page, told), Some(first)) => {
                let late = told.duration_since(first) > FOLLOW_WINDOW;
                if late || moved || open.restored.is_some() {
                    found.push(format!(
                        "device {number} jumped to {page}: late {late}, moved {moved}"
                    ));
                }
                let server = world.server();
                let chosen = |user| server.chosen.contains(&(user, open.chapter, page));
                if page != 0 && !(0..3).any(chosen) {
                    found.push(format!("device {number} jumped to {page}, never chosen"));
                }
            }
        }
    }
    found
}

/// No open chapter was moved after its reader moved, after the window, or when it was restored.
fn check_jumps(world: &World) {
    let mut found = Vec::new();
    for (number, device) in world.devices.iter().enumerate() {
        for open in device.open.iter().chain(&device.under) {
            found.extend(jumps(world, (number, open)));
        }
    }
    world.server().violations.extend(found);
}

/// The latest move no request carried is still stored and waits.
fn check_loss(world: &World, step: &Step) {
    let mut server = world.server();
    for (number, device) in world.devices.iter().enumerate() {
        let had = super::device::stamps(&device.line.database);
        server
            .had
            .extend(had.into_iter().map(|stamp| (number, stamp)));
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
        // A guest's row is given to the account, or up, by the first pull after a sign-in.
        if key.1 != 0 {
            let found = format!("lost move after {step:?}: device, user, chapter {key:?}");
            server.violations.insert(found);
        }
    }
}

/// A held move: once the reader has seen what was on its way, the page on the screen is kept, to
/// be sent.
fn check_owed(world: &mut World) {
    for number in 0..world.devices.len() {
        let device = &world.devices[number];
        let waits = device.death.waiting.load(Ordering::SeqCst) > 0;
        if let Some(owed) = device.owed.filter(|_| !waits) {
            pay(world, number, owed);
            world.devices[number].owed = None;
        }
    }
}

/// The screen that still owes the move. A guest who signed in goes on only where the account has
/// no row, held move or not.
fn owing(device: &Device, owed: Owed) -> Option<&Open> {
    let now = (device.openings, device.user);
    let same = now == (owed.opening, owed.user);
    device
        .open
        .as_ref()
        .filter(|open| same && open.user == owed.user && open.opening == owed.opening)
}

fn pay(world: &World, number: usize, owed: Owed) {
    let device = &world.devices[number];
    let Some(open) = owing(device, owed) else {
        return;
    };
    let page = open.screen.current_page();
    let row = device.own(owed.user, chapter_of(owed.chapter).as_str());
    let stored = row.is_some_and(|(kept, sync, _)| kept == page && sync == "unsynced");
    let mut server = world.server();
    server.chosen.insert((owed.user, owed.chapter, page));
    server.chosen.insert((0, owed.chapter, page));
    let place = (number, owed.user, owed.chapter);
    if stored {
        server
            .unsent
            .insert((number, owed.user, owed.chapter), page);
    } else if !server
        .pushed
        .contains(&(number, owed.user, owed.chapter, page))
        && !server.missing.contains(&owed.chapter)
    {
        let found = format!("a held move was not saved after seen: {place:?} page {page}");
        server.violations.insert(found);
    }
}

fn check(world: &mut World, step: &Step) {
    check_owed(world);
    check_jumps(world);
    check_loss(world, step);
}

async fn wait(world: &mut World, seconds: u64) {
    sleep(Duration::from_secs(seconds)).await;
    bury(world);
    settled().await;
}

/// Everything goes right from now on: nothing fails, every chapter is closed and every app is
/// started again, in the foreground with the server there.
async fn calm(world: &mut World) {
    {
        let mut server = world.server();
        server.invalid.clear();
        server.refusals.clear();
    }
    for number in 0..world.devices.len() {
        world.devices[number].close_all();
        locked(&world.devices[number].line.faults).clear();
    }
    // What still runs or waits for its delay ends.
    wait(world, 30).await;
    for number in 0..world.devices.len() {
        revive(world, number);
    }
    settled().await;
}

fn revive(world: &mut World, number: usize) {
    let device = &mut world.devices[number];
    locked(&device.line.faults).clear();
    device.death.armed.store(false, Ordering::SeqCst);
    device.restart();
    shown(world, number, Shown::Foreground);
    reach(world, number, Link::Reachable);
}

/// Every device runs for both users until it is quiet, and then nothing more is sent.
pub async fn settle(world: &mut World) {
    calm(world).await;
    for _ in 0..4 {
        round(world).await;
    }
    let carried = world.server().carried;
    round(world).await;
    // With nothing new, an hour sends nothing at all.
    let written = world.server().clock;
    wait(world, 3600).await;
    let sent = world.server().carried;
    let after = (sent, world.server().clock);
    if after != (carried, written) {
        world.violation("something is sent for ever".to_owned());
    }
    check_agreement(world);
    check_marks(world);
}

async fn round(world: &mut World) {
    for number in 0..world.devices.len() {
        for user in [1, 2] {
            sign(world, number, user).await;
            wait(world, 61).await;
        }
    }
}

/// Every device has of every chapter what the server has.
fn check_agreement(world: &World) {
    let mut found = Vec::new();
    for device in 0..world.devices.len() {
        for user in [1, 2] {
            for number in 0..CHAPTERS {
                let local = world.devices[device].own(user, chapter_of(number).as_str());
                let server = world.server();
                let stored = server.rows.get(&(user, number));
                let live = stored.filter(|row| row.state == RowState::Live);
                let wanted = live.map(as_stored);
                if local != wanted && !server.missing.contains(&number) {
                    found.push(format!(
                        "device {device} user {user} chapter {number}: {local:?} is not {wanted:?}"
                    ));
                }
            }
        }
    }
    world.server().violations.extend(found);
}

/// Every mark of an account reached it, unless the server refused it.
fn check_marks(world: &World) {
    let mut server = world.server();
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
