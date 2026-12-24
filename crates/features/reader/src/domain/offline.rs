//! What the screen knows of the connection and of the chapters next to the open one: the
//! offline state (`READ-O2`, `READ-O3`) and the neighbours with their availability (`READ-O5`).
//! No message string and no Boolean field: each answer is a variant.

use gatuno_content::Manifest;
use gatuno_core::ChapterId;

/// Whether the server answers, as `http` knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reach {
    /// The server answers, or nothing has disproved it yet.
    Reachable,
    /// The server does not answer.
    Unreachable,
}

/// Whether a chapter is downloaded on this device, from its record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Held {
    /// There is no finished download.
    #[default]
    NotDownloaded,
    /// The download is done.
    Downloaded,
}

/// The state of a chapter that did not open because the server does not answer and nothing on
/// this device opens it (`READ-O2`). It is not a failure: the screen shows the offline view with
/// Retry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Offline {
    /// How many Retry tries found the server still not answering since the chapter went
    /// offline, so the screen can announce "still offline" once per failed try (`READ-O3`). It
    /// counts only the tries of the Retry command: the automatic reload on reconnect
    /// (`READ-O4`) does not add to it.
    pub still_offline: u32,
}

impl Offline {
    /// The same state after one more failed try.
    #[must_use]
    pub const fn tried_again(self) -> Self {
        Self {
            still_offline: self.still_offline.saturating_add(1),
        }
    }
}

/// One chapter next to the open one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Neighbour {
    /// There is no such chapter, or no link to it is known: the links come from the detail
    /// response of the open chapter, and a chapter never fetched has none.
    None,
    /// It can be opened: downloaded, or the server answers.
    Available(ChapterId),
    /// It exists, the server does not answer and it is not downloaded.
    NotDownloaded(ChapterId),
}

impl Neighbour {
    /// The chapter of the link, when there is one.
    #[must_use]
    pub const fn chapter(&self) -> Option<&ChapterId> {
        match self {
            Self::None => None,
            Self::Available(chapter) | Self::NotDownloaded(chapter) => Some(chapter),
        }
    }

    /// The neighbour for `link`: available unless the server does not answer and the chapter is
    /// not downloaded.
    #[must_use]
    pub fn resolve(link: Option<&ChapterId>, reach: Reach, held: Held) -> Self {
        let make = match (reach, held) {
            (Reach::Unreachable, Held::NotDownloaded) => Self::NotDownloaded,
            _ => Self::Available,
        };
        link.cloned().map_or(Self::None, make)
    }
}

/// The links to the previous and the next chapter, before their availability is known.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Links {
    /// The previous chapter.
    pub previous: Option<ChapterId>,
    /// The next chapter.
    pub next: Option<ChapterId>,
}

impl Links {
    /// The links of a manifest: none when the response that made it carried none.
    #[must_use]
    pub fn of(manifest: &Manifest) -> Self {
        manifest
            .chapter
            .neighbours
            .as_ref()
            .map(|found| Self {
                previous: found.previous.clone(),
                next: found.next.clone(),
            })
            .unwrap_or_default()
    }
}

/// The chapters before and after the open one (`READ-O5`), live: they change with the server
/// being reachable and with the downloads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Neighbours {
    /// The previous chapter.
    pub previous: Neighbour,
    /// The next chapter.
    pub next: Neighbour,
}

impl Neighbours {
    /// No neighbour is known.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            previous: Neighbour::None,
            next: Neighbour::None,
        }
    }

    /// The neighbours of `links` with the server `reach`, where `held` says whether each of the
    /// two is downloaded (previous, then next).
    #[must_use]
    pub fn resolve(links: &Links, reach: Reach, held: (Held, Held)) -> Self {
        Self {
            previous: Neighbour::resolve(links.previous.as_ref(), reach, held.0),
            next: Neighbour::resolve(links.next.as_ref(), reach, held.1),
        }
    }
}
