//! Writes that take long, fail, overlap or outlive their screen. A held write ends when the test
//! says so.

use std::sync::Arc;

use gatuno_preferences::{ReaderNumber, SensitiveContent, StepDirection, Theme};
use gatuno_settings::Screen;
use gatuno_settings::domain::{Change, WriteError};
use gatuno_testkit::{FakeSecretStore, RefusedPort};
use tempfile::TempDir;

use super::log::{listen, logged};
use super::rig::{Outcome, Rig, offline, real, until};

const DARK: Change = Change::Theme(Theme::Dark);
const LIGHT: Change = Change::Theme(Theme::Light);

fn theme(screen: &Screen) -> Theme {
    screen.state().theme
}

async fn fails(rig: &Rig, change: Change) {
    let screen = rig.settings.open_hub();
    let states = screen.watch();
    let before = screen.state();
    rig.hold().end(Outcome::Fails);
    assert_eq!(screen.write(change).await, Err(WriteError::NotWritten));
    assert_eq!(screen.state(), before);
    assert_eq!(states.has_changed().ok(), Some(false));
}

#[test]
fn a_failed_write_is_typed_and_leaves_the_state_as_it_was() {
    real(async {
        let (_port, rig) = offline(None);
        fails(&rig, DARK).await;
        fails(&rig, Change::SensitiveContent(SensitiveContent::Shown)).await;
        let step = StepDirection::Increase;
        fails(&rig, Change::Step(ReaderNumber::FontSize, step)).await;
        let screen = rig.settings.open_hub();
        assert_eq!(screen.write(DARK).await, Ok(()));
        assert_eq!(theme(&screen), Theme::Dark);
    });
}

#[test]
fn an_unreadable_file_is_a_failure_of_its_own() {
    real(async {
        let port = RefusedPort::bind().expect("port");
        let directory = TempDir::new().expect("directory");
        // It exists and is no file, so it cannot be read.
        std::fs::create_dir(directory.path().join("settings.json")).expect("made");
        let secrets = Arc::new(FakeSecretStore::new());
        let rig = Rig::over(&port.uri(), None, (secrets, directory));
        let screen = rig.settings.open_hub();
        assert_eq!(screen.write(DARK).await, Err(WriteError::Unreadable));
        assert_eq!(theme(&screen), Theme::System);
    });
}

/// The state shows what is stored, so the switch does not jump there and back.
#[test]
fn the_state_changes_when_the_write_ends_and_not_before() {
    real(async {
        let (_port, rig) = offline(None);
        let screen = rig.settings.open_hub();
        let held = rig.hold();
        let write = screen.write(DARK);
        held.runs();
        assert_eq!(theme(&screen), Theme::System);
        held.end(Outcome::Stores);
        assert_eq!(write.await, Ok(()));
        assert_eq!(theme(&screen), Theme::Dark);
    });
}

/// Two quick choices, the first of which takes long and ends as `first`. The answers are awaited
/// the other way round: the order is the one of the calls.
async fn last_of_two(first: Outcome) -> (Result<(), WriteError>, Theme) {
    let (_port, rig) = offline(None);
    let screen = rig.settings.open_hub();
    let held = rig.hold();
    let (dark, light) = (screen.write(DARK), screen.write(LIGHT));
    held.runs();
    held.end(first);
    assert_eq!(light.await, Ok(()));
    (dark.await, theme(&screen))
}

#[test]
fn the_last_of_two_quick_choices_stays() {
    let stored = real(last_of_two(Outcome::Stores));
    assert_eq!(stored, (Ok(()), Theme::Light));
    let failed = real(last_of_two(Outcome::Fails));
    assert_eq!(failed, (Err(WriteError::NotWritten), Theme::Light));
}

#[test]
fn a_failed_last_choice_leaves_the_one_before() {
    real(async {
        let (_port, rig) = offline(None);
        let screen = rig.settings.open_hub();
        let (first, second) = (rig.hold(), rig.hold());
        let (dark, light) = (screen.write(DARK), screen.write(LIGHT));
        first.end(Outcome::Stores);
        second.end(Outcome::Fails);
        assert_eq!(dark.await, Ok(()));
        assert_eq!(light.await, Err(WriteError::NotWritten));
        assert_eq!(theme(&screen), Theme::Dark);
    });
}

/// The panic of a write leaves its line in the log, and the queue goes on.
#[test]
fn a_write_that_panics_is_logged_and_the_next_one_is_stored() {
    listen();
    real(async {
        let (_port, rig) = offline(None);
        let screen = rig.settings.open_hub();
        let held = rig.hold();
        let write = screen.write(DARK);
        held.runs();
        // The file panics when the test never says how the write ends.
        drop(held);
        assert_eq!(write.await, Err(WriteError::Stopped));
        assert_eq!(theme(&screen), Theme::System);
        assert_eq!(screen.write(LIGHT).await, Ok(()));
        assert_eq!(theme(&screen), Theme::Light);
    });
    assert!(logged("the write of a setting ended abnormally"));
}

/// The hub and one of its pages are two screens and one queue.
#[test]
fn two_screens_store_in_the_order_of_the_calls() {
    real(async {
        let (_port, rig) = offline(None);
        let (hub, page) = (rig.settings.open_hub(), rig.settings.open_hub());
        let held = rig.hold();
        let (dark, light) = (page.write(DARK), hub.write(LIGHT));
        held.end(Outcome::Stores);
        assert_eq!((light.await, dark.await), (Ok(()), Ok(())));
        until(&page, |state| state.theme == Theme::Light).await;
    });
}

#[test]
fn a_write_is_carried_out_when_its_screen_closes_and_nobody_waits() {
    real(async {
        let (_port, rig) = offline(None);
        let screen = rig.settings.open_hub();
        let held = rig.hold();
        drop(screen.write(DARK));
        drop(screen.write(LIGHT));
        held.runs();
        drop(screen);
        held.end(Outcome::Stores);
        let next = rig.settings.open_hub();
        until(&next, |state| state.theme == Theme::Light).await;
    });
}

#[test]
fn a_closed_screen_tells_nothing_more() {
    real(async {
        let (_port, rig) = offline(None);
        let (closed, open) = (rig.settings.open_hub(), rig.settings.open_hub());
        let mut states = closed.watch();
        closed.close();
        drop(closed);
        assert!(states.changed().await.is_err());
        assert_eq!(open.write(DARK).await, Ok(()));
        until(&open, |state| state.theme == Theme::Dark).await;
        assert_eq!(states.borrow().theme, Theme::System);
    });
}
