//! The values of `preferences` in the state, all with the server unreachable (`SET-O1`).

use std::sync::Arc;

use gatuno_preferences::{
    DyslexiaPreset, FontFamily, Italics, ReaderNumber, ReaderTheme, ReaderValues, ReadingRuler,
    SensitiveContent, StepDirection, TextAlignment, Theme, open,
};
use gatuno_settings::domain::Change;
use gatuno_testkit::FakeSecretStore;

use super::rig::{ANA, Rig, offline, real, until};

#[test]
fn a_fresh_device_shows_the_defaults_and_its_server() {
    let (port, rig) = real(async { offline(Some(ANA)) });
    let state = rig.settings.open_hub().state();
    assert_eq!(state.theme, Theme::System);
    assert_eq!(state.sensitive_content, SensitiveContent::Hidden);
    assert_eq!(state.reader, ReaderValues::default());
    let host = port.uri().replace("http://", "");
    assert_eq!(
        state.server_host,
        Some(host.trim_end_matches('/').to_owned())
    );
}

#[test]
fn the_host_has_no_path_and_no_default_port() {
    let rig = real(async { Rig::on("https://manga.example:443/api", None) });
    let host = rig.settings.open_hub().state().server_host;
    assert_eq!(host.as_deref(), Some("manga.example"));
}

/// A change from outside, as the reader's sheet makes one.
#[test]
fn the_state_follows_a_change_another_screen_makes() {
    real(async {
        let (_port, rig) = offline(None);
        let screen = rig.settings.open_hub();
        rig.preferences.set_theme(Theme::Slate).expect("stored");
        until(&screen, |state| state.theme == Theme::Slate).await;
        let shown = SensitiveContent::Shown;
        rig.preferences
            .set_sensitive_content(shown)
            .expect("stored");
        until(&screen, |state| state.sensitive_content == shown).await;
        let sepia = ReaderTheme::Sepia;
        rig.preferences.set_reader_theme(sepia).expect("stored");
        until(&screen, |state| state.reader.style.theme == sepia).await;
    });
}

async fn stores(rig: &Rig, theme: Theme) {
    let screen = rig.settings.open_hub();
    assert_eq!(screen.write(Change::Theme(theme)).await, Ok(()));
    assert_eq!(screen.state().theme, theme);
    let path = rig.directory.path().join("settings.json");
    let reopened = open(path, Arc::new(FakeSecretStore::new()));
    assert_eq!(reopened.theme().get(), theme);
}

#[test]
fn every_theme_is_stored_in_the_file() {
    real(async {
        let (_port, rig) = offline(None);
        stores(&rig, Theme::Light).await;
        stores(&rig, Theme::Dark).await;
        stores(&rig, Theme::TrueDark).await;
        stores(&rig, Theme::Dracula).await;
        stores(&rig, Theme::Slate).await;
        stores(&rig, Theme::System).await;
    });
}

const READER_CHANGES: [Change; 6] = [
    Change::ReaderTheme(ReaderTheme::Cream),
    Change::FontFamily(FontFamily::Lexend),
    Change::TextAlignment(TextAlignment::Justify),
    Change::Italics(Italics::Suppressed),
    Change::ReadingRuler(ReadingRuler::Enabled),
    Change::Step(ReaderNumber::FontSize, StepDirection::Increase),
];

/// The defaults after [`READER_CHANGES`].
fn changed_reader() -> ReaderValues {
    let before = ReaderValues::default();
    let mut values = before.stepped(ReaderNumber::FontSize, StepDirection::Increase);
    values.style.theme = ReaderTheme::Cream;
    values.style.font_family = FontFamily::Lexend;
    values.style.alignment = TextAlignment::Justify;
    values.style.italics = Italics::Suppressed;
    values.style.reading_ruler = ReadingRuler::Enabled;
    values
}

#[test]
fn every_other_change_reaches_its_own_value() {
    real(async {
        let (_port, rig) = offline(None);
        let screen = rig.settings.open_hub();
        // Queued in this order, so the last answer comes after every write.
        drop(READER_CHANGES.map(|change| screen.write(change)));
        let shown = SensitiveContent::Shown;
        let last = screen.write(Change::SensitiveContent(shown)).await;
        let state = screen.state();
        assert_eq!((last, state.sensitive_content), (Ok(()), shown));
        assert_eq!(state.reader, changed_reader());
        let preset = Change::DyslexiaPreset(DyslexiaPreset::Enabled);
        assert_eq!(screen.write(preset).await, Ok(()));
        assert_eq!(screen.state().reader.preset(), DyslexiaPreset::Enabled);
    });
}
