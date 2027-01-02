//! Pure value objects and common ports shared by every Gatuno crate.
//!
//! This crate has no I/O dependencies. Domain layers may import only this
//! crate and the standard library.

mod address;
mod ask;
mod error_code;
mod generation;
mod identifier;
mod link;
mod operations;
mod origin;

pub use crate::address::{InvalidAddress, ServerAddress};
pub use crate::ask::{Ask, ServerPresence, Waiting};
pub use crate::error_code::ErrorCode;
pub use crate::generation::{Generation, RequestScope};
pub use crate::identifier::{BookId, ChapterId, DeviceId, InvalidId, UserId};
pub use crate::link::{InvalidLink, LinkTarget};
pub use crate::operations::{Cancelled, Operations, Registration};
pub use crate::origin::{InvalidOrigin, ServerOrigin};

/// The core tier object, built first by `gatuno-ffi`. It carries nothing yet.
#[derive(Debug)]
pub struct CoreInfo {}

impl CoreInfo {
    /// Builds the object.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}

#[cfg(test)]
mod tests {
    use crate::CoreInfo;

    #[test]
    fn build_returns_the_stub() {
        assert_eq!(format!("{:?}", CoreInfo::build()), "CoreInfo");
    }
}
