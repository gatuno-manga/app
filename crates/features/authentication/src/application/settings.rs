//! The object of the MFA settings page.

use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::AbortHandle;
use zeroize::Zeroizing;

use crate::application::jobs;
use crate::application::page::{Job, Page, Plan, Shown};
use crate::application::sealed::Sealed;
use crate::domain::{
    Changes, Code, MfaActivity, MfaPhase, MfaSettingsState, TotpStatus, Visit, Visitors,
};

/// One MFA settings page (`SET-C11`). Dropping it closes it. Every call returns at once and
/// touches memory only.
#[derive(Debug)]
pub struct MfaSettings {
    page: Arc<Page>,
    visitors: Arc<dyn Visitors>,
    follower: AbortHandle,
}

impl MfaSettings {
    /// A page that reads the status of who is signed in, and starts over when that changes.
    #[must_use]
    pub fn open(visitors: Arc<dyn Visitors>, runtime: &Handle) -> Self {
        let page = Arc::new(Page::new(runtime.clone()));
        // Made before the first read, so no change is missed.
        let changes = visitors.changes();
        let follower = follow((Arc::clone(&page), Arc::clone(&visitors)), changes);
        Self {
            page,
            visitors,
            follower: runtime.spawn(follower).abort_handle(),
        }
    }

    /// The state now. Right after a change of user it says nothing about the one before.
    #[must_use]
    pub fn state(&self) -> MfaSettingsState {
        self.page.state_for(self.visitors.user().as_ref())
    }

    /// A receiver of the state: the current value, then each change.
    #[must_use]
    pub fn watch(&self) -> watch::Receiver<MfaSettingsState> {
        self.page.watch()
    }

    /// The secret of the set-up, while the phase is [`MfaPhase::Setup`].
    #[must_use]
    pub fn setup_secret(&self) -> Option<String> {
        self.reveal(|shown| match shown {
            Shown::Setup(key) => Some(key.get().secret.clone()),
            Shown::Codes(_) => None,
        })
    }

    /// The `otpauth://` link of the set-up, while the phase is [`MfaPhase::Setup`].
    #[must_use]
    pub fn authenticator_link(&self) -> Option<String> {
        self.reveal(|shown| match shown {
            Shown::Setup(key) => Some(key.get().link.clone()),
            Shown::Codes(_) => None,
        })
    }

    /// The backup codes, while the phase is [`MfaPhase::BackupCodes`]; empty otherwise.
    #[must_use]
    pub fn backup_codes(&self) -> Vec<String> {
        let codes = self.reveal(|shown| match shown {
            Shown::Codes(codes) => Some(codes.get().0.clone()),
            Shown::Setup(_) => None,
        });
        codes.unwrap_or_default()
    }

    fn reveal<T>(&self, read: impl FnOnce(&Shown) -> Option<T>) -> Option<T> {
        self.page.reveal(self.visitors.user().as_ref(), read)
    }

    /// Reads the status again after a failed load (`SET-O3`).
    pub fn retry(&self) {
        self.page.command(again);
    }

    /// Starts a set-up from the status page, to enable the second factor. While it is on this does
    /// nothing: [`MfaSettings::reconfigure`] is for that.
    pub fn begin_setup(&self) {
        self.page.command(set_up);
    }

    /// Confirms the set-up with the code the authenticator shows. An empty or malformed code is a
    /// field error and is not sent.
    pub fn confirm_setup(&self, typed: String) {
        let typed = Zeroizing::new(typed);
        self.page
            .command(|visit, state| confirm(visit, state, &typed));
    }

    /// Leaves the set-up: the secret is wiped and the status is read again. While the set-up is
    /// being confirmed it does nothing: the second factor could be on with backup codes nobody
    /// saw. When that did happen, after a lost answer, the status says so
    /// ([`MfaFailure::CodesNotSeen`](crate::domain::MfaFailure::CodesNotSeen)).
    pub fn cancel_setup(&self) {
        self.page
            .command(|visit, state| leave(visit, state, MfaPhase::Setup));
    }

    /// The user has saved the backup codes: they are wiped and the status is read again.
    pub fn codes_saved(&self) {
        self.page
            .command(|visit, state| leave(visit, state, MfaPhase::BackupCodes));
    }

    /// Turns the second factor off with a TOTP or backup code. An empty or malformed code is a
    /// field error and is not sent.
    pub fn disable(&self, typed: String) {
        let typed = Zeroizing::new(typed);
        self.page
            .command(|visit, state| disable(visit, state, &typed));
    }

    /// Replaces the authenticator and the backup codes: turns the second factor off with a TOTP or
    /// backup code, then starts a set-up. It stays off until the new set-up is confirmed, also
    /// when the set-up cannot start or the page is closed in between: the screen says so first.
    /// An empty or malformed code is a field error and is not sent.
    pub fn reconfigure(&self, typed: String) {
        let typed = Zeroizing::new(typed);
        self.page
            .command(|visit, state| reconfigure(visit, state, &typed));
    }

    /// Closes the object: ends the request that runs and wipes the secret and the codes. The
    /// server may still do what it was asked.
    pub fn close(&self) {
        self.follower.abort();
        self.page.close();
    }
}

impl Drop for MfaSettings {
    fn drop(&mut self) {
        self.close();
    }
}

fn again(visit: Arc<dyn Visit>, state: MfaSettingsState) -> Plan<impl Job> {
    let busy = state.doing(MfaActivity::Loading);
    match state.phase {
        MfaPhase::Unavailable => Plan::Run(busy, jobs::load(visit, state.confirmation)),
        _ => Plan::Ignore,
    }
}

fn set_up(visit: Arc<dyn Visit>, state: MfaSettingsState) -> Plan<impl Job> {
    let busy = MfaSettingsState::at(state.phase).doing(MfaActivity::StartingSetup);
    match state.phase {
        MfaPhase::Status(TotpStatus::Disabled) => Plan::Run(busy, jobs::begin(visit)),
        _ => Plan::Ignore,
    }
}

fn leave(visit: Arc<dyn Visit>, state: MfaSettingsState, phase: MfaPhase) -> Plan<impl Job> {
    if state.phase == phase {
        let busy = MfaSettingsState::loading().recalling(state.confirmation);
        Plan::Run(busy, jobs::load(visit, state.confirmation))
    } else {
        Plan::Ignore
    }
}

fn confirm(visit: Arc<dyn Visit>, state: MfaSettingsState, typed: &str) -> Plan<impl Job> {
    let before = state.confirmation;
    let page = MfaSettingsState::at(state.phase).recalling(before);
    let busy = page.doing(MfaActivity::ConfirmingSetup);
    match (state.phase, Code::check(typed).map(Sealed::new)) {
        (MfaPhase::Setup, Ok(code)) => Plan::Run(busy, jobs::confirm(visit, (before, code))),
        (MfaPhase::Setup, Err(error)) => Plan::Refuse(page.refused(error)),
        _ => Plan::Ignore,
    }
}

fn disable(visit: Arc<dyn Visit>, state: MfaSettingsState, typed: &str) -> Plan<impl Job> {
    let busy = MfaSettingsState::at(state.phase).doing(MfaActivity::Disabling);
    while_on(state, typed, |asked| {
        Plan::Run(busy, jobs::disable(visit, asked))
    })
}

fn reconfigure(visit: Arc<dyn Visit>, state: MfaSettingsState, typed: &str) -> Plan<impl Job> {
    let busy = MfaSettingsState::at(state.phase).doing(MfaActivity::StartingSetup);
    while_on(state, typed, |asked| {
        Plan::Run(busy, jobs::reconfigure(visit, asked))
    })
}

/// What `run` plans with a code that turns the second factor off, while it is on.
fn while_on<J>(
    state: MfaSettingsState,
    typed: &str,
    run: impl FnOnce((TotpStatus, Sealed<Code>)) -> Plan<J>,
) -> Plan<J> {
    let MfaPhase::Status(known @ TotpStatus::Enabled { .. }) = state.phase else {
        return Plan::Ignore;
    };
    match Code::check(typed).map(Sealed::new) {
        Ok(code) => run((known, code)),
        Err(error) => Plan::Refuse(MfaSettingsState::at(state.phase).refused(error)),
    }
}

/// Follows the session: the page starts over for another user, and for the same one after a
/// sign-out. A change that leaves the session the same (other roles) changes nothing.
async fn follow((page, visitors): (Arc<Page>, Arc<dyn Visitors>), mut changes: Box<dyn Changes>) {
    page.welcome(visitors.visit());
    while changes.next().await {
        meet(&page, visitors.as_ref());
    }
}

/// Starts over unless the session is the one the page is for.
fn meet(page: &Arc<Page>, visitors: &dyn Visitors) {
    let same = page.visit().is_some_and(|visit| visit.is_current());
    if !same {
        page.welcome(visitors.visit());
    }
}
