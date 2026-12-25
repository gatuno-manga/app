//! What the page of the download rules shows.

use gatuno_preferences::DownloadRules;

/// Whether the saved rules are known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// They are not: the rules shown are the defaults and no choice is taken.
    Loading,
    /// They are.
    Ready,
}

/// What every open page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    /// Whether the saved rules are known.
    pub phase: Phase,
    /// The saved rules, under the choices that are not stored yet.
    pub rules: DownloadRules,
}

/// The state of one page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    /// What every open page shows.
    pub shown: Shown,
    /// How many choices of this page were not saved and are shown no more. The page says so when it
    /// grows.
    pub failed_saves: u32,
}
