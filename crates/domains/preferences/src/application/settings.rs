//! The settings object: typed watchable values over the settings file, and the protected lock
//! values over the secret store.

use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::watch;

use super::document::Document;
use super::setting::Setting;
use crate::domain::{
    BookType, DeviceCredential, DownloadNetwork, DownloadRules, DyslexiaPreset, FontFamily,
    Italics, LockMode, LockSnapshot, LockValues, PreferencesError, ProtectedFailure, ProtectedKey,
    ProtectedRead, ProtectedValues, ReaderNumber, ReaderStyle, ReaderTheme, ReaderValues,
    ReadingRuler, SensitiveContent, SettingsText, StepDirection, TextAlignment, Theme,
};

/// The grace period when none is stored, in whole seconds.
const DEFAULT_GRACE_SECONDS: u32 = 60;

/// The settings: reads, writes and watches. Built once; share it behind an `Arc`.
#[derive(Debug)]
pub struct Settings {
    file: Arc<dyn SettingsText>,
    protected: Arc<dyn ProtectedValues>,
    document: Mutex<Document>,
    theme: Setting<Theme>,
    sensitive_content: Setting<SensitiveContent>,
    downloads: Setting<DownloadRules>,
    reader: Setting<ReaderValues>,
    lock: Setting<LockSnapshot>,
}

impl Settings {
    /// Reads the file and the three protected values. A missing or corrupt file gives the
    /// defaults, and a failed read of a protected value is a result of that value, not an error.
    #[must_use]
    pub fn new(file: Arc<dyn SettingsText>, protected: Arc<dyn ProtectedValues>) -> Self {
        let text = file.read().ok().flatten();
        let document = Document::parse(text.as_deref());
        let lock = read_lock(protected.as_ref());
        Self {
            theme: Setting::new(document.theme()),
            sensitive_content: Setting::new(document.sensitive_content()),
            downloads: Setting::new(document.download_rules()),
            reader: Setting::new(document.reader()),
            lock: Setting::new(lock),
            document: Mutex::new(document),
            file,
            protected,
        }
    }

    /// The theme (`SET-C2`).
    #[must_use]
    pub const fn theme(&self) -> &Setting<Theme> {
        &self.theme
    }

    /// The sensitive-content choice (`SET-C3`).
    #[must_use]
    pub const fn sensitive_content(&self) -> &Setting<SensitiveContent> {
        &self.sensitive_content
    }

    /// The download rule of each book type (`DOWN-C13`, the value half).
    #[must_use]
    pub const fn downloads(&self) -> &Setting<DownloadRules> {
        &self.downloads
    }

    /// The reader values (`READ-C16` to `READ-C22`): one value, so a watcher sees every change
    /// of the reader and the state of the dyslexia preset together.
    #[must_use]
    pub const fn reader(&self) -> &Setting<ReaderValues> {
        &self.reader
    }

    /// The three protected lock values, each read by itself (`LOCK-C9`).
    #[must_use]
    pub const fn lock(&self) -> &Setting<LockSnapshot> {
        &self.lock
    }

    /// Stores the theme.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`]; the previous value stays.
    pub fn set_theme(&self, theme: Theme) -> Result<(), PreferencesError> {
        self.patch(|document| document.set_theme(theme))?;
        self.theme.publish(theme);
        Ok(())
    }

    /// Stores the sensitive-content choice.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`]; the previous value stays.
    pub fn set_sensitive_content(&self, value: SensitiveContent) -> Result<(), PreferencesError> {
        self.patch(|document| document.set_sensitive_content(value))?;
        self.sensitive_content.publish(value);
        Ok(())
    }

    /// Stores the download rule of one book type.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`]; the previous rules stay.
    pub fn set_download_rule(
        &self,
        book_type: BookType,
        network: DownloadNetwork,
    ) -> Result<(), PreferencesError> {
        self.patch(|document| document.set_download_rule(book_type, network))?;
        self.downloads
            .publish(self.downloads.get().with(book_type, network));
        Ok(())
    }

    /// Applies `change` to a copy of the document and writes it; the document is replaced only
    /// when the write succeeded.
    fn patch(&self, change: impl FnOnce(&mut Document)) -> Result<(), PreferencesError> {
        let mut guard = self.document.lock().unwrap_or_else(PoisonError::into_inner);
        let mut next = guard.clone();
        change(&mut next);
        let written = self.file.write(&next.render());
        written.map_err(|_| PreferencesError::FileWrite)?;
        *guard = next;
        drop(guard);
        Ok(())
    }

    /// Stores the reader theme.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`]; the previous value stays.
    pub fn set_reader_theme(&self, theme: ReaderTheme) -> Result<(), PreferencesError> {
        let style = |was: ReaderStyle| ReaderStyle { theme, ..was };
        change_reader(self, |values| values.with_style(style(values.style)))
    }

    /// Stores the font family of the reader.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`]; the previous value stays.
    pub fn set_font_family(&self, family: FontFamily) -> Result<(), PreferencesError> {
        let style = |was: ReaderStyle| ReaderStyle {
            font_family: family,
            ..was
        };
        change_reader(self, |values| values.with_style(style(values.style)))
    }

    /// Stores the paragraph alignment of the reader.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`]; the previous value stays.
    pub fn set_text_alignment(&self, alignment: TextAlignment) -> Result<(), PreferencesError> {
        let style = |was: ReaderStyle| ReaderStyle { alignment, ..was };
        change_reader(self, |values| values.with_style(style(values.style)))
    }

    /// Stores whether the reader draws italics.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`]; the previous value stays.
    pub fn set_italics(&self, italics: Italics) -> Result<(), PreferencesError> {
        let style = |was: ReaderStyle| ReaderStyle { italics, ..was };
        change_reader(self, |values| values.with_style(style(values.style)))
    }

    /// Stores whether the reading ruler is on.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`]; the previous value stays.
    pub fn set_reading_ruler(&self, ruler: ReadingRuler) -> Result<(), PreferencesError> {
        let style = |was: ReaderStyle| ReaderStyle {
            reading_ruler: ruler,
            ..was
        };
        change_reader(self, |values| values.with_style(style(values.style)))
    }

    /// Moves one number of the reader by one step. A step at a limit changes nothing and
    /// writes nothing.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`]; the previous value stays.
    pub fn step_reader(
        &self,
        number: ReaderNumber,
        direction: StepDirection,
    ) -> Result<(), PreferencesError> {
        change_reader(self, |values| values.stepped(number, direction))
    }

    /// Turns the dyslexia preset on or off (`READ-C21`). A call for the state it already has
    /// changes nothing and writes nothing.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`]; the previous values and the previous state stay.
    pub fn set_dyslexia_preset(&self, preset: DyslexiaPreset) -> Result<(), PreferencesError> {
        change_reader(self, |values| values.with_preset(preset))
    }

    /// Reads the three protected values again and publishes them. A value that was unreadable
    /// for now is asked again; nothing is rewritten or deleted.
    pub fn refresh_lock(&self) -> LockSnapshot {
        let snapshot = read_lock(self.protected.as_ref());
        self.lock.publish(snapshot);
        snapshot
    }

    /// Stores the lock switch.
    ///
    /// # Errors
    /// [`PreferencesError`] when the protected store failed; the previous value stays.
    pub fn set_lock_mode(&self, mode: LockMode) -> Result<(), PreferencesError> {
        self.protected
            .write(ProtectedKey::LockMode, mode.as_wire())?;
        self.refresh_lock();
        Ok(())
    }

    /// Stores the grace period in whole seconds.
    ///
    /// # Errors
    /// [`PreferencesError`] when the protected store failed; the previous value stays.
    pub fn set_grace_seconds(&self, seconds: u32) -> Result<(), PreferencesError> {
        self.protected
            .write(ProtectedKey::GraceSeconds, &seconds.to_string())?;
        self.refresh_lock();
        Ok(())
    }

    /// Stores whether the device credential is allowed.
    ///
    /// # Errors
    /// [`PreferencesError`] when the protected store failed; the previous value stays.
    pub fn set_device_credential(
        &self,
        credential: DeviceCredential,
    ) -> Result<(), PreferencesError> {
        self.protected
            .write(ProtectedKey::DeviceCredential, credential.as_wire())?;
        self.refresh_lock();
        Ok(())
    }

    /// Replaces the three protected values with the values the caller gives, under a fresh key.
    /// The crate never calls it by itself and holds no rule for the values.
    ///
    /// # Errors
    /// [`PreferencesError`] when the store failed; the call can be repeated with the same values.
    pub fn recover(&self, values: LockValues) -> Result<(), PreferencesError> {
        let written = self.write_all(values);
        self.refresh_lock();
        written
    }

    fn write_all(&self, values: LockValues) -> Result<(), PreferencesError> {
        self.protected.clear()?;
        self.protected
            .write(ProtectedKey::LockMode, values.mode.as_wire())?;
        self.protected.write(
            ProtectedKey::GraceSeconds,
            &values.grace_seconds.to_string(),
        )?;
        self.protected
            .write(ProtectedKey::DeviceCredential, values.credential.as_wire())?;
        Ok(())
    }

    /// A receiver of the lock values, starting at the current ones.
    #[must_use]
    pub fn watch_lock(&self) -> watch::Receiver<LockSnapshot> {
        self.lock.subscribe()
    }
}

/// Applies `change` to the reader values and stores what differs, in one write. The lock is held
/// from the read of the current values to their replacement, so two commands at once never lose
/// a change; values equal to the current ones are not written at all.
fn change_reader(
    settings: &Settings,
    change: impl FnOnce(ReaderValues) -> ReaderValues,
) -> Result<(), PreferencesError> {
    let mut guard = settings
        .document
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let current = settings.reader.get();
    let next = change(current);
    if next == current {
        return Ok(());
    }
    let document = guard.with_reader(&current, &next);
    let written = settings.file.write(&document.render());
    written.map_err(|_| PreferencesError::FileWrite)?;
    *guard = document;
    settings.reader.publish(next);
    drop(guard);
    Ok(())
}

/// How to read one entry: its key, its default and how its text parses.
struct Entry<T> {
    key: ProtectedKey,
    default: T,
    parse: fn(&str) -> Option<T>,
}

impl<T> Entry<T> {
    fn parsed(&self, text: &str) -> ProtectedRead<T> {
        (self.parse)(text).map_or(ProtectedRead::KeyGone, ProtectedRead::Value)
    }

    /// Reads the entry. A text that does not parse cannot be trusted and counts as a lost key.
    fn read(self, protected: &dyn ProtectedValues) -> ProtectedRead<T> {
        match protected.read(self.key) {
            Ok(Some(text)) => self.parsed(&text),
            Ok(None) => ProtectedRead::Missing(self.default),
            Err(ProtectedFailure::Transient) => ProtectedRead::UnreadableForNow,
            Err(ProtectedFailure::KeyGone) => ProtectedRead::KeyGone,
        }
    }
}

fn parse_seconds(text: &str) -> Option<u32> {
    text.parse().ok()
}

fn read_lock(protected: &dyn ProtectedValues) -> LockSnapshot {
    LockSnapshot {
        mode: Entry {
            key: ProtectedKey::LockMode,
            default: LockMode::default(),
            parse: LockMode::from_wire,
        }
        .read(protected),
        grace_seconds: Entry {
            key: ProtectedKey::GraceSeconds,
            default: DEFAULT_GRACE_SECONDS,
            parse: parse_seconds,
        }
        .read(protected),
        credential: Entry {
            key: ProtectedKey::DeviceCredential,
            default: DeviceCredential::default(),
            parse: DeviceCredential::from_wire,
        }
        .read(protected),
    }
}
