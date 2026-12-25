//! What the commands of the MFA settings page do, each to its end. A job never sends its request
//! twice: a code is used once (`AUTH-C17`), and a set-up started again would replace the secret
//! the user just saved.

use std::sync::Arc;

use crate::application::page::{Next, Shown};
use crate::application::sealed::Sealed;
use crate::domain::{
    BackupCodes, Code, Failure, MfaFailure, MfaPhase, MfaSettingsState, SetupKey, TotpStatus, Visit,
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

/// Reads the status.
pub(super) async fn load(visit: Arc<dyn Visit>) -> Next {
    plain(visit.status().await.map_or_else(unavailable, status))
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
pub(super) async fn confirm(visit: Arc<dyn Visit>, code: Sealed<Code>) -> Next {
    let confirmed = visit.confirm(code.get()).await;
    drop(code);
    match confirmed {
        Ok(codes) => enabled(codes),
        // The server has no set-up to confirm: another device ended it.
        Err(failure @ MfaFailure::Other(Failure::Rejected)) => {
            plain(known_after(visit.as_ref(), TotpStatus::Disabled, failure).await)
        }
        Err(failure) => still_set_up(visit.as_ref(), failure).await,
    }
}

async fn still_set_up(visit: &dyn Visit, failure: MfaFailure) -> Next {
    if failure.is_access() {
        // Only to renew the token, for the next try. What it answers is not shown.
        visit.status().await.ok();
    }
    plain(MfaSettingsState::at(MfaPhase::Setup).failed(failure))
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
