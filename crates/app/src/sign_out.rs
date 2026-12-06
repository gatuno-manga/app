//! The sign-out flow (#555).
//!
//! [`start`] is the step #380 calls at start; #555 fills it.

/// Whether a sign-out is still pending from the last run. Returned by the bootstrap
/// entry of #402.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClearSessionPending {
    /// Nothing is pending.
    None,
    /// A sign-out was marked pending and must finish.
    Pending,
}

/// Why the start step failed. No case exists yet: #555 adds them.
#[derive(Debug, Eq, PartialEq, thiserror::Error)]
pub enum SignOutError {}

/// The start step of the sign-out flow. Called by #380, filled by #555. Does nothing and
/// succeeds for both values here.
///
/// # Errors
///
/// Never, until #555 adds its error cases.
#[must_use]
pub const fn start(_pending: ClearSessionPending) -> Result<(), SignOutError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{ClearSessionPending, start};

    #[test]
    fn start_succeeds_for_both_values() {
        assert_eq!(start(ClearSessionPending::None), Ok(()));
        assert_eq!(start(ClearSessionPending::Pending), Ok(()));
    }
}
