//! Where the state comes from.

use std::fmt::Debug;
use std::sync::Arc;

use gatuno_account::{Account, Watch as AccountWatch};
use gatuno_preferences::{Settings as Preferences, Watch as PreferenceWatch};

use crate::domain::{Changes, Facts, PortFuture, ScreenLockPort, Server, State, Users};

/// What the hub reads. Every read touches memory only.
#[derive(Debug, Clone)]
pub struct Sources {
    /// The values the hub shows, and the switch of the app lock.
    pub preferences: Arc<Preferences>,
    /// The profile.
    pub account: Arc<Account>,
    /// Who is signed in.
    pub users: Arc<dyn Users>,
    /// Whether the device can authenticate.
    pub screen_lock: Arc<dyn ScreenLockPort>,
    /// The address of the server.
    pub server: Arc<dyn Server>,
}

impl Sources {
    /// The state as it is now.
    pub(super) fn state(&self) -> State {
        State::from(Facts {
            user: self.users.current(),
            profile: self.account.profile().current(),
            theme: self.preferences.theme().get(),
            sensitive_content: self.preferences.sensitive_content().get(),
            reader: self.preferences.reader().get(),
            lock: self.preferences.lock().get().state(),
            screen_lock: self.screen_lock.current(),
            server_host: self.server.host(),
        })
    }

    /// The changes of everything the state is joined from, from now on.
    pub(super) fn changes(&self) -> [Box<dyn Changes>; 7] {
        [
            self.users.changes(),
            Box::new(self.account.profile()),
            Box::new(self.preferences.theme().subscribe()),
            Box::new(self.preferences.sensitive_content().subscribe()),
            Box::new(self.preferences.reader().subscribe()),
            Box::new(self.preferences.lock().subscribe()),
            self.screen_lock.changes(),
        ]
    }
}

/// A watch of `preferences` or of `account` as a source of changes.
macro_rules! changes_of {
    ($watch:ident) => {
        impl<T: Clone + Send + Sync + Debug> Changes for $watch<T> {
            fn next(&mut self) -> PortFuture<'_, Option<()>> {
                Box::pin(async move { self.changed().await.map(drop) })
            }
        }
    };
}

changes_of!(PreferenceWatch);
changes_of!(AccountWatch);
