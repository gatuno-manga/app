//! The network rule of a book type and the pure decision it gives (`DOWN-C13`, `DOWN-G3`).
//!
//! The rules are the values of `preferences`, the network is the value of `device` the shell
//! feeds; this module only decides whether a file may start under both.

use std::fmt;

use gatuno_core::ChapterId;
use gatuno_preferences::{BookType, DownloadNetwork, DownloadRules};

use crate::domain::ports::PortFuture;

/// What kind of network the device is on, as the crate reads it from `device`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bearer {
    /// A network the user is not charged for.
    Unmetered,
    /// A metered network (mobile data).
    Metered,
    /// No network. Whether the server answers is [`Link`](crate::domain::Link)'s question, so
    /// this never holds a file by itself ([`Verdict::Undecided`]).
    Absent,
}

/// What the rules and the network are now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terms {
    /// The rule of each book type.
    pub rules: DownloadRules,
    /// The network.
    pub bearer: Bearer,
}

/// Whether a file of a book type may start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// It may.
    Allow,
    /// It waits for an unmetered network (`DOWN-G3`).
    Hold,
    /// The rule asks for an unmetered network and there is none at all: nothing is held for it, and
    /// nothing held is let go, or a chapter would start each time mobile data drops (#852).
    Undecided,
}

impl Terms {
    /// Whether a file of a book of type `book` may start now.
    #[must_use]
    pub const fn verdict(self, book: BookType) -> Verdict {
        match (self.rules.get(book), self.bearer) {
            (DownloadNetwork::WifiOnly, Bearer::Metered) => Verdict::Hold,
            (DownloadNetwork::WifiOnly, Bearer::Absent) => Verdict::Undecided,
            (DownloadNetwork::WifiOnly, Bearer::Unmetered)
            | (DownloadNetwork::WifiAndMobile, _) => Verdict::Allow,
        }
    }
}

/// The rules and the network, as a value that changes.
pub trait Policy: Send + Sync + fmt::Debug {
    /// The terms now.
    fn current(&self) -> Terms;

    /// A handle that wakes when either changes.
    fn watch(&self) -> Box<dyn PolicyWatch>;
}

/// A handle on the terms.
pub trait PolicyWatch: Send + fmt::Debug {
    /// Waits for the next change; never returns when the source is gone.
    fn changed(&mut self) -> PortFuture<'_, Terms>;
}

/// The book type of a chapter, from what the device has cached.
pub trait Kinds: Send + Sync + fmt::Debug {
    /// The type of the book of `chapter`; [`BookType::Other`] for an untyped book or one this
    /// device has not seen (`DOWN-C13`).
    fn book_type_of(&self, chapter: &ChapterId) -> BookType;
}
