//! The settings object: typed watchable values over the settings file, and the protected lock
//! values over the secret store.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::document::Document;
use super::setting::Setting;
use super::watch::Watch;
use crate::domain::{
    BookType, DEFAULT_GRACE_SECONDS, DeviceCredential, DownloadNetwork, DownloadRules,
    DyslexiaPreset, FileState, FontFamily, Italics, LockChoices, LockMode, LockSnapshot,
    LockValues, MarkError, PreferencesError, ProtectedFailure, ProtectedKey, ProtectedRead,
    ProtectedValues, ReaderNumber, ReaderStyle, ReaderTheme, ReaderValues, ReadingRuler, Replacing,
    SensitiveContent, SettingsText, SettingsTextError, StepDirection, TextAlignment, Theme,
};

/// What a write must do before it replaces the file.
#[derive(Debug)]
enum Pending {
    /// The document is what the file holds, or the file is missing.
    Settled,
    /// The file exists but could not be read; the document is the defaults, not the file.
    Unreadable,
    /// The file held this text, which is not a JSON object; it is copied aside before the
    /// first write replaces it.
    Corrupt(String),
}

/// The document and what a write must do first.
#[derive(Debug)]
struct Store {
    document: Document,
    pending: Pending,
}

impl Store {
    const fn file_state(&self) -> FileState {
        match self.pending {
            Pending::Unreadable => FileState::Unread,
            Pending::Settled | Pending::Corrupt(_) => FileState::Read,
        }
    }
}

fn load(read: Result<Option<String>, SettingsTextError>) -> Store {
    let Ok(text) = read else {
        let document = Document::parse(None);
        return Store {
            document,
            pending: Pending::Unreadable,
        };
    };
    let document = Document::parse(text.as_deref());
    let pending = match text {
        Some(raw) if !Document::is_object(&raw) => Pending::Corrupt(raw),
        _ => Pending::Settled,
    };
    Store { document, pending }
}

/// Reads an unreadable file again and copies a corrupt one aside; answers the document when it
/// was loaded again.
fn ready_to_write(
    file: &dyn SettingsText,
    store: &mut Store,
) -> Result<Option<Document>, PreferencesError> {
    let reloaded = reload(file, store)?;
    keep_corrupt(file, store)?;
    Ok(reloaded)
}

fn reload(
    file: &dyn SettingsText,
    store: &mut Store,
) -> Result<Option<Document>, PreferencesError> {
    if !matches!(store.pending, Pending::Unreadable) {
        return Ok(None);
    }
    let read = file.read();
    read.as_ref()
        .map_err(|_| PreferencesError::FileUnreadable)?;
    *store = load(read);
    Ok(Some(store.document.clone()))
}

fn keep_corrupt(file: &dyn SettingsText, store: &mut Store) -> Result<(), PreferencesError> {
    let Pending::Corrupt(text) = &store.pending else {
        return Ok(());
    };
    let kept = file.set_aside(text);
    kept.map_err(|_| PreferencesError::FileWrite)?;
    store.pending = Pending::Settled;
    Ok(())
}

/// The settings: reads, writes and watches. Built once; share it behind an `Arc`.
#[derive(Debug)]
pub struct Settings {
    file: Arc<dyn SettingsText>,
    protected: Arc<dyn ProtectedValues>,
    document: Mutex<Store>,
    file_state: Setting<FileState>,
    theme: Setting<Theme>,
    sensitive_content: Setting<SensitiveContent>,
    downloads: Setting<DownloadRules>,
    reader: Setting<ReaderValues>,
    lock: Setting<LockSnapshot>,
    lock_choices: Setting<LockChoices>,
    /// What the notice after an unlock says: the choices, until the person answered it.
    lock_notice: Setting<LockChoices>,
    /// Whether the notice was answered since the last loss, in this process.
    notice_answered: AtomicBool,
    /// Held from a write or a read of the protected values to the publishing of what was read, so
    /// a read that began before a write never publishes the old values over the new ones.
    protected_turn: Mutex<()>,
}

impl Settings {
    /// Reads the file and the three protected values. A missing or corrupt file gives the
    /// defaults, and so does one that cannot be read; a write then reads it again first and is
    /// refused while it still cannot (`FileUnreadable`), so the file is never replaced unread.
    /// A corrupt file is copied aside before the first write. A failed read of a protected value is a result of that value, not an error.
    #[must_use]
    pub fn new(file: Arc<dyn SettingsText>, protected: Arc<dyn ProtectedValues>) -> Self {
        let store = load(file.read());
        let lock = read_lock(protected.as_ref());
        Self {
            file_state: Setting::new(store.file_state()),
            theme: Setting::new(store.document.theme()),
            sensitive_content: Setting::new(store.document.sensitive_content()),
            downloads: Setting::new(store.document.download_rules()),
            reader: Setting::new(store.document.reader()),
            lock: Setting::new(lock),
            lock_choices: Setting::new(read_choices(protected.as_ref())),
            lock_notice: Setting::new(read_choices(protected.as_ref())),
            notice_answered: AtomicBool::new(false),
            protected_turn: Mutex::new(()),
            document: Mutex::new(store),
            file,
            protected,
        }
    }

    /// Whether the values are those of the file. While they are not, the file exists and could not
    /// be read, and every value is its default (`SET-C8`: such a value is not the saved one).
    #[must_use]
    pub const fn file_state(&self) -> &Setting<FileState> {
        &self.file_state
    }

    /// Reads the file again when it could not be read, and publishes the values it holds. It does
    /// nothing once the file was read. It reads the disk: not for the main thread.
    ///
    /// # Errors
    /// [`PreferencesError::FileUnreadable`] while it still cannot be read.
    pub fn read_again(&self) -> Result<(), PreferencesError> {
        let mut guard = self.document.lock().unwrap_or_else(PoisonError::into_inner);
        let reloaded = reload(self.file.as_ref(), &mut guard)?;
        drop(reloaded.inspect(|document| self.publish_all(document)));
        drop(guard);
        Ok(())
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

    /// Whether the person is still to be told that a choice of the lock went back to its
    /// default. Only recover sets it.
    #[must_use]
    pub const fn lock_choices(&self) -> &Setting<LockChoices> {
        &self.lock_choices
    }

    /// What the notice after an unlock has to say: [`lock_choices`](Self::lock_choices) until
    /// the notice is answered, and again after a later replacement that puts a choice back to its
    /// default.
    #[must_use]
    pub const fn lock_notice(&self) -> &Setting<LockChoices> {
        &self.lock_notice
    }

    /// The person answered the notice. The page of the lock still says it. It touches memory
    /// only.
    pub fn answer_lock_notice(&self) {
        self.notice_answered.store(true, Ordering::SeqCst);
        self.lock_notice.publish(LockChoices::Kept);
    }

    /// The person was told. It writes the disk: not for the main thread.
    ///
    /// # Errors
    /// [`PreferencesError`] when it still counts as not told.
    pub fn told_lock_choices(&self) -> Result<(), PreferencesError> {
        let _turn = self.take_protected_turn();
        self.protected.forget_replaced()?;
        self.publish_choices();
        Ok(())
    }

    fn publish_choices(&self) {
        let choices = read_choices(self.protected.as_ref());
        self.lock_choices.publish(choices);
        let said = said_by_notice(&self.notice_answered, choices);
        self.lock_notice.publish(said);
    }

    /// Stores the theme.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`] or [`PreferencesError::FileUnreadable`]; the previous value stays.
    pub fn set_theme(&self, theme: Theme) -> Result<(), PreferencesError> {
        self.patch(
            |document| document.set_theme(theme),
            || self.theme.publish(theme),
        )
    }

    /// Stores the sensitive-content choice.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`] or [`PreferencesError::FileUnreadable`]; the previous value stays.
    pub fn set_sensitive_content(&self, value: SensitiveContent) -> Result<(), PreferencesError> {
        self.patch(
            |document| document.set_sensitive_content(value),
            || self.sensitive_content.publish(value),
        )
    }

    /// Stores the download rule of one book type.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`] or [`PreferencesError::FileUnreadable`]; the previous rules stay.
    pub fn set_download_rule(
        &self,
        book_type: BookType,
        network: DownloadNetwork,
    ) -> Result<(), PreferencesError> {
        let rules = || self.downloads.get().with(book_type, network);
        self.patch(
            |document| document.set_download_rule(book_type, network),
            || self.downloads.publish(rules()),
        )
    }

    /// Makes the document safe to write over the file: an unreadable file is read again (and
    /// the values it holds published), and a corrupt one is copied aside.
    fn prepare(&self, store: &mut Store) -> Result<(), PreferencesError> {
        let reloaded = ready_to_write(self.file.as_ref(), store)?;
        drop(reloaded.inspect(|document| self.publish_all(document)));
        Ok(())
    }

    fn publish_all(&self, document: &Document) {
        self.theme.publish(document.theme());
        self.sensitive_content.publish(document.sensitive_content());
        self.downloads.publish(document.download_rules());
        self.reader.publish(document.reader());
        // Last: who sees the file read sees its values.
        self.file_state.publish(FileState::Read);
    }

    /// Applies `change` to a copy of the document and writes it; the document is replaced only
    /// when the write succeeded. `publish` tells the new value under the lock of the write, so
    /// two writes at once publish in the order they are stored and neither undoes the other.
    fn patch(
        &self,
        change: impl FnOnce(&mut Document),
        publish: impl FnOnce(),
    ) -> Result<(), PreferencesError> {
        let mut guard = self.document.lock().unwrap_or_else(PoisonError::into_inner);
        self.prepare(&mut guard)?;
        let mut next = guard.document.clone();
        change(&mut next);
        let written = self.file.write(&next.render());
        written.map_err(|_| PreferencesError::FileWrite)?;
        guard.document = next;
        publish();
        drop(guard);
        Ok(())
    }

    /// Stores the reader theme.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`] or [`PreferencesError::FileUnreadable`]; the previous value stays.
    pub fn set_reader_theme(&self, theme: ReaderTheme) -> Result<(), PreferencesError> {
        let style = |was: ReaderStyle| ReaderStyle { theme, ..was };
        change_reader(self, |values| values.with_style(style(values.style)))
    }

    /// Stores the font family of the reader.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`] or [`PreferencesError::FileUnreadable`]; the previous value stays.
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
    /// [`PreferencesError::FileWrite`] or [`PreferencesError::FileUnreadable`]; the previous value stays.
    pub fn set_text_alignment(&self, alignment: TextAlignment) -> Result<(), PreferencesError> {
        let style = |was: ReaderStyle| ReaderStyle { alignment, ..was };
        change_reader(self, |values| values.with_style(style(values.style)))
    }

    /// Stores whether the reader draws italics.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`] or [`PreferencesError::FileUnreadable`]; the previous value stays.
    pub fn set_italics(&self, italics: Italics) -> Result<(), PreferencesError> {
        let style = |was: ReaderStyle| ReaderStyle { italics, ..was };
        change_reader(self, |values| values.with_style(style(values.style)))
    }

    /// Stores whether the reading ruler is on.
    ///
    /// # Errors
    /// [`PreferencesError::FileWrite`] or [`PreferencesError::FileUnreadable`]; the previous value stays.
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
    /// [`PreferencesError::FileWrite`] or [`PreferencesError::FileUnreadable`]; the previous value stays.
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
    /// [`PreferencesError::FileWrite`] or [`PreferencesError::FileUnreadable`]; the previous values and the previous state stay.
    pub fn set_dyslexia_preset(&self, preset: DyslexiaPreset) -> Result<(), PreferencesError> {
        change_reader(self, |values| values.with_preset(preset))
    }

    /// Reads the three protected values again and publishes them. A value that was unreadable
    /// for now is asked again; nothing is rewritten or deleted.
    pub fn refresh_lock(&self) -> LockSnapshot {
        let _turn = self.take_protected_turn();
        self.publish_lock()
    }

    pub(super) fn take_protected_turn(&self) -> MutexGuard<'_, ()> {
        let turn = self.protected_turn.lock();
        turn.unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads and publishes, for a caller that holds the turn.
    fn publish_lock(&self) -> LockSnapshot {
        let snapshot = read_lock(self.protected.as_ref());
        self.lock.publish(snapshot);
        snapshot
    }

    /// Stores one entry. While a replacement of all of them is not complete one alone cannot be
    /// trusted, so the write is refused as with a lost key: only recover starts over. For a caller
    /// that holds the turn.
    pub(super) fn write_in_turn(
        &self,
        key: ProtectedKey,
        text: &str,
    ) -> Result<(), PreferencesError> {
        whole(self.protected.as_ref())?;
        self.protected.write(key, text)?;
        self.publish_lock();
        Ok(())
    }

    /// Stores the lock switch.
    ///
    /// # Errors
    /// [`PreferencesError`] when the protected store failed; the previous value stays.
    pub fn set_lock_mode(&self, mode: LockMode) -> Result<(), PreferencesError> {
        self.lock_turn().set_mode(mode)
    }

    /// Stores the grace period in whole seconds.
    ///
    /// # Errors
    /// [`PreferencesError`] when the protected store failed; the previous value stays.
    pub fn set_grace_seconds(&self, seconds: u32) -> Result<(), PreferencesError> {
        self.lock_turn().set_grace_seconds(seconds)
    }

    /// Stores whether the device credential is allowed.
    ///
    /// # Errors
    /// [`PreferencesError`] when the protected store failed; the previous value stays.
    pub fn set_device_credential(
        &self,
        credential: DeviceCredential,
    ) -> Result<(), PreferencesError> {
        self.lock_turn().set_device_credential(credential)
    }

    /// Replaces the three protected values with the values the caller gives, under a fresh key
    /// when the old one is gone. The crate never calls it by itself and holds no rule for the
    /// values.
    ///
    /// It is all or nothing for whoever reads: from before the first entry is touched to after the
    /// last one is stored the switch reads as lost, so the app stays locked, also in a process
    /// that starts after this one was stopped in between.
    ///
    /// The entries are written over first, so a failure that passes takes no value that could be
    /// read. They are deleted, with their key, when that does not work and it may not pass: the key
    /// is gone, a replacement before this one did not end either, or the lock is turned off, which
    /// needs none of the old values. A key that fails at every use in a way the store takes for a
    /// passing one is replaced like this, at the latest by the second call.
    ///
    /// # Errors
    /// [`PreferencesError`] when a store failed; the call can be repeated with the same values.
    pub fn recover(&self, values: LockValues) -> Result<(), PreferencesError> {
        self.lock_turn().recover(values)
    }

    /// [`Settings::recover`] for a caller that holds the turn.
    pub(super) fn recover_in_turn(&self, values: LockValues) -> Result<(), PreferencesError> {
        let written = self.replace_all(values);
        self.publish_lock();
        // Only a replacement that ended is told: until then the app stays locked.
        written.inspect(|()| self.publish_choices())
    }

    fn replace_all(&self, values: LockValues) -> Result<(), PreferencesError> {
        let repeated = self.protected.replacing() == Replacing::Begun;
        // Kept before a value is touched: whoever reads a default later cannot know it was one.
        // When what follows fails first, the person may be told of a loss that did not happen,
        // which is the safe side.
        let lost = keep_if_replaced(self.protected.as_ref(), values)?;
        // A new loss is said again, whatever was answered before.
        self.notice_answered.fetch_and(!lost, Ordering::SeqCst);
        self.protected.begin_replacing()?;
        match (self.write_all(values), repeated, values.mode) {
            (Ok(()), ..) => Ok(()),
            (Err(PreferencesError::ProtectedKeyGone), ..)
            | (Err(_), true, _)
            | (Err(_), _, LockMode::Disabled) => self.write_anew(values),
            (Err(passing), false, LockMode::Enabled) => Err(passing),
        }?;
        self.protected.end_replacing()?;
        Ok(())
    }

    fn write_anew(&self, values: LockValues) -> Result<(), PreferencesError> {
        self.protected.clear()?;
        self.write_all(values)
    }

    fn write_all(&self, values: LockValues) -> Result<(), PreferencesError> {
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

    /// A watch handle of the lock values, starting at the current ones.
    #[must_use]
    pub fn watch_lock(&self) -> Watch<LockSnapshot> {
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
    settings.prepare(&mut guard)?;
    let current = settings.reader.get();
    let next = change(current);
    if next == current {
        return Ok(());
    }
    let document = guard.document.with_reader(&current, &next);
    let written = settings.file.write(&document.render());
    written.map_err(|_| PreferencesError::FileWrite)?;
    guard.document = document;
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

fn whole(protected: &dyn ProtectedValues) -> Result<(), PreferencesError> {
    match protected.replacing() {
        Replacing::Whole => Ok(()),
        Replacing::Begun => Err(PreferencesError::ProtectedKeyGone),
    }
}

fn read_lock(protected: &dyn ProtectedValues) -> LockSnapshot {
    let stored = read_entries(protected);
    match protected.replacing() {
        Replacing::Whole => stored,
        Replacing::Begun => stored.while_replacing(),
    }
}

/// Keeps that the person is to be told when `new` puts a choice back to its default, and answers
/// whether it does. The entries are read as [`read_lock`] gives them: one that a replacement left
/// missing is lost, not at its default.
fn keep_if_replaced(protected: &dyn ProtectedValues, new: LockValues) -> Result<bool, MarkError> {
    let lost = read_lock(protected).replaces_a_choice(&new);
    if lost {
        protected.keep_replaced()?;
    }
    Ok(lost)
}

/// What the notice says of `choices`: nothing once it was answered.
fn said_by_notice(answered: &AtomicBool, choices: LockChoices) -> LockChoices {
    if answered.load(Ordering::SeqCst) {
        LockChoices::Kept
    } else {
        choices
    }
}

fn read_choices(protected: &dyn ProtectedValues) -> LockChoices {
    if protected.replaced_untold() {
        LockChoices::Replaced
    } else {
        LockChoices::Kept
    }
}

fn read_entries(protected: &dyn ProtectedValues) -> LockSnapshot {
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
