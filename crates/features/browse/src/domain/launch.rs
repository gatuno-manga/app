//! The launch intent (`BOOK-C10`): what another screen asks the books list to do.

use crate::domain::query::Query;
use crate::domain::sort::Sort;

/// The part of the screen that takes the keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LaunchFocus {
    /// The search field.
    Search,
}

/// One launch intent. A part that is `None` leaves the list as it is.
///
/// Two intents that ask the same are still two: [`Launch::nonce`] tells them apart, never the
/// value. The caller mints one nonce per opening of the destination and sends the same nonce
/// when it sends the same opening again, such as after a rotation. The list knows only the nonce
/// it applied last, so the caller sends no opening again once it sent a newer one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Launch {
    /// The number of the opening.
    pub nonce: u64,
    /// Where to put the focus.
    pub focus: Option<LaunchFocus>,
    /// The sort to preset.
    pub sort: Option<Sort>,
}

/// A focus an intent asked for and the screen has not given yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FocusRequest {
    /// The nonce of the intent, which the screen gives back when it took the focus. Two requests
    /// in a row are thereby two values, though no state between them was seen.
    pub nonce: u64,
    /// What to focus.
    pub target: LaunchFocus,
}

impl Launch {
    /// The focus it asks for.
    #[must_use]
    pub fn focus_request(&self) -> Option<FocusRequest> {
        let nonce = self.nonce;
        self.focus.map(|target| FocusRequest { nonce, target })
    }
}

/// What the screen is built from.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Opening {
    /// The query before the intent.
    pub query: Query,
    /// The intent of the destination.
    pub launch: Option<Launch>,
    /// The nonce of the last intent an earlier object of the same screen applied, which the
    /// caller saved: after process death the same destination comes again, already applied.
    pub applied: Option<u64>,
}

impl Opening {
    /// The intent, unless it was applied before.
    #[must_use]
    pub fn fresh(&self) -> Option<Launch> {
        self.launch
            .filter(|launch| self.applied != Some(launch.nonce))
    }
}
