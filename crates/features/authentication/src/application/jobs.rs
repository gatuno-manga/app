//! What the commands of the MFA settings page do, each to its end. A job never sends its request
//! twice: a code is used once (`AUTH-C17`), and a set-up started again would replace the secret
//! the user just saved.

use std::sync::Arc;

use crate::application::page::{Next, Shown};
use crate::application::sealed::Sealed;
use crate::domain::{
    BackupCodes, Code, Confirmation, Failure, MfaFailure, MfaPhase, MfaSettingsState, SetupKey,
    TotpStatus, Visit,
};

const fn plain(state: MfaSettingsState) -> Next {
    Next { state, shown: None }
}

const fn status(status: TotpStatus) -> MfaSettingsState {
    MfaSettingsState::at(MfaPhase::Status(status))
}

const fn unavailable(failure: MfaFailure) -> MfaSettingsState {
    MfaSettingsState::at(MfaPhase::Unavailable).failed(failure)
}

/// Reads the status, for a page that remembers `confirmation`.
pub(super) async fn load(visit: Arc<dyn Visit>, confirmation: Confirmation) -> Next {
    plain(match visit.status().await {
        Ok(now) => settled(now, confirmation),
        Err(failure) => unavailable(failure).recalling(confirmation),
    })
}

/// The status page. A second factor that is on after a confirmation in doubt was turned on by it,
/// and its backup codes were never shown.
const fn settled(now: TotpStatus, confirmation: Confirmation) -> MfaSettingsState {
    match (now, confirmation) {
        (TotpStatus::Enabled { .. }, Confirmation::InDoubt) => {
            status(now).failed(MfaFailure::CodesNotSeen)
        }
        _ => status(now),
    }
}

/// Starts a set-up on a page that shows `known`.
pub(super) async fn begin(visit: Arc<dyn Visit>, known: TotpStatus) -> Next {
    match visit.begin().await {
        Ok(key) => set_up(key),
        Err(failure) => plain(known_after(visit.as_ref(), known, failure).await),
    }
}

const fn set_up(key: SetupKey) -> Next {
    Next {
        state: MfaSettingsState::at(MfaPhase::Setup),
        shown: Some(Shown::Setup(Sealed::new(key))),
    }
}

const fn enabled(codes: BackupCodes) -> Next {
    Next {
        state: MfaSettingsState::at(MfaPhase::BackupCodes),
        shown: Some(Shown::Codes(Sealed::new(codes))),
    }
}

/// The status page after `failure`: read again when what it showed may be wrong.
async fn known_after(
    visit: &dyn Visit,
    known: TotpStatus,
    failure: MfaFailure,
) -> MfaSettingsState {
    if !failure.leaves_doubt() {
        return status(known).failed(failure);
    }
    let read = visit.status().await;
    read.map_or_else(unavailable, |now| status(now).failed(failure))
}

/// Confirms the set-up on the page. The secret stays there after a failure, so another code can
/// be tried: also after no answer, for the api takes a second code of a set-up it has confirmed
/// and hands out new backup codes.
///
/// The page remembers a confirmation in doubt, `before` being what it remembers already: a code
/// used by a lost answer is refused as a wrong one next.
pub(super) async fn confirm(
    visit: Arc<dyn Visit>,
    (before, code): (Confirmation, Sealed<Code>),
) -> Next {
    let confirmed = visit.confirm(code.get()).await;
    drop(code);
    match confirmed {
        Ok(codes) => enabled(codes),
        // The server has no set-up to confirm: another device ended it.
        Err(failure @ MfaFailure::Other(Failure::Rejected)) => {
            plain(known_after(visit.as_ref(), TotpStatus::Disabled, failure).await)
        }
        Err(failure) => still_set_up(visit.as_ref(), (before, failure)).await,
    }
}

async fn still_set_up(visit: &dyn Visit, (before, failure): (Confirmation, MfaFailure)) -> Next {
    let now = doubt_after(visit, failure).await;
    let doubt = [before, now].contains(&Confirmation::InDoubt);
    let confirmation = if doubt {
        Confirmation::InDoubt
    } else {
        Confirmation::Settled
    };
    let page = MfaSettingsState::at(MfaPhase::Setup).failed(failure);
    plain(page.recalling(confirmation))
}

/// Whether the confirmation that ended with `failure` may have worked. After a refused access
/// token and an answer that was not understood the status is read: it renews the token for the
/// next try, and a second factor that is off settles the doubt.
async fn doubt_after(visit: &dyn Visit, failure: MfaFailure) -> Confirmation {
    let unclear = failure == MfaFailure::Other(Failure::Unexpected);
    let off = (failure.is_access() || unclear) && visit.status().await == Ok(TotpStatus::Disabled);
    if failure.may_have_worked() && !off {
        Confirmation::InDoubt
    } else {
        Confirmation::Settled
    }
}

/// Turns the second factor off on a page that shows `known`. When the status read after a doubt
/// says it is off, it worked.
pub(super) async fn disable(
    visit: Arc<dyn Visit>,
    (known, code): (TotpStatus, Sealed<Code>),
) -> Next {
    let disabled = visit.disable(code.get()).await;
    drop(code);
    let state = match disabled {
        Ok(()) => status(TotpStatus::Disabled),
        Err(failure) => known_after(visit.as_ref(), known, failure).await,
    };
    let off = state.phase == MfaPhase::Status(TotpStatus::Disabled);
    plain(if off {
        status(TotpStatus::Disabled)
    } else {
        state
    })
}
