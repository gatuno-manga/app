//! When a choice of the lock goes back to its default, that is kept until somebody says the person
//! was told (#980).

#![cfg(test)]

use std::path::PathBuf;
use std::sync::Arc;

use gatuno_preferences::{
    DeviceCredential, LockChoices, LockMode, LockValues, PreferencesError, ProtectedRead, Settings,
    open,
};
use gatuno_session::{Owner, SecretStore};
use gatuno_testkit::FakeSecretStore;
use tempfile::TempDir;

/// What the unlock writes over lost values, and what the reset writes but for the switch.
const DEFAULTS: LockValues = LockValues {
    mode: LockMode::Enabled,
    grace_seconds: 60,
    credential: DeviceCredential::Allowed,
};

const RESET: LockValues = LockValues {
    mode: LockMode::Disabled,
    ..DEFAULTS
};

const STRICT_GRACE: LockValues = LockValues {
    grace_seconds: 0,
    ..DEFAULTS
};

const BIOMETRIC_ONLY: LockValues = LockValues {
    credential: DeviceCredential::Denied,
    ..DEFAULTS
};

struct Rig {
    secrets: Arc<FakeSecretStore>,
    directory: TempDir,
}

impl Rig {
    fn new() -> Self {
        Self {
            secrets: Arc::default(),
            directory: TempDir::new().expect("directory"),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    /// What a new process reads.
    fn process(&self) -> Settings {
        let store: Arc<dyn SecretStore> = self.secrets.clone();
        open(self.path("settings.json"), store)
    }

    /// A rig whose person chose `values`.
    fn chose(values: LockValues) -> Self {
        let rig = Self::new();
        let settings = rig.process();
        settings.set_lock_mode(values.mode).expect("mode");
        settings
            .set_grace_seconds(values.grace_seconds)
            .expect("grace");
        settings
            .set_device_credential(values.credential)
            .expect("credential");
        rig
    }
}

fn told(settings: &Settings) -> LockChoices {
    settings.lock_choices().get()
}

#[test]
fn values_written_over_a_lost_key_are_told_until_somebody_was() {
    for wanted in [DEFAULTS, RESET] {
        let rig = Rig::chose(BIOMETRIC_ONLY);
        rig.secrets.invalidate(Owner::Preferences);
        let settings = rig.process();
        assert_eq!(told(&settings), LockChoices::Kept, "nothing written yet");
        settings.recover(wanted).expect("written");
        assert_eq!(told(&settings), LockChoices::Replaced);
        assert_eq!(told(&rig.process()), LockChoices::Replaced, "a new process");
        settings.told_lock_choices().expect("told");
        assert_eq!(told(&settings), LockChoices::Kept);
        assert_eq!(told(&rig.process()), LockChoices::Kept);
    }
}

#[test]
fn a_readable_choice_that_is_put_back_to_its_default_is_told() {
    for chosen in [STRICT_GRACE, BIOMETRIC_ONLY] {
        let rig = Rig::chose(chosen);
        let settings = rig.process();
        settings.recover(RESET).expect("reset");
        assert_eq!(told(&settings), LockChoices::Replaced, "{chosen:?}");
    }
}

#[test]
fn values_that_keep_every_choice_are_not_told() {
    for (chosen, written) in [
        (DEFAULTS, RESET),
        (BIOMETRIC_ONLY, BIOMETRIC_ONLY),
        (STRICT_GRACE, STRICT_GRACE),
    ] {
        let rig = Rig::chose(chosen);
        let settings = rig.process();
        settings.recover(written).expect("written");
        assert_eq!(told(&settings), LockChoices::Kept, "{chosen:?} {written:?}");
    }
    // Nothing was chosen yet.
    let fresh = Rig::new().process();
    fresh.recover(DEFAULTS).expect("written");
    assert_eq!(told(&fresh), LockChoices::Kept);
}

/// A default that nobody could be told about would pass for the person's choice.
#[test]
fn a_replacement_that_cannot_keep_that_it_is_to_be_told_touches_no_value() {
    let rig = Rig::chose(BIOMETRIC_ONLY);
    let mark = rig.path("settings.json.lock-rewrite-untold");
    let settings = rig.process();
    std::fs::create_dir(&mark).expect("in the way");
    let refused = settings.recover(RESET);
    assert_eq!(refused, Err(PreferencesError::FileWrite));
    let read = rig.process().lock().get();
    assert_eq!(read.mode, ProtectedRead::Value(LockMode::Enabled));
    assert_eq!(
        read.credential,
        ProtectedRead::Value(DeviceCredential::Denied)
    );
}

#[test]
fn a_mark_that_cannot_be_removed_is_still_to_be_told() {
    let rig = Rig::new();
    std::fs::create_dir(rig.path("settings.json.lock-rewrite-untold")).expect("in the way");
    let settings = rig.process();
    assert_eq!(told(&settings), LockChoices::Replaced);
    assert_eq!(
        settings.told_lock_choices(),
        Err(PreferencesError::FileWrite)
    );
    assert_eq!(told(&settings), LockChoices::Replaced);
}
