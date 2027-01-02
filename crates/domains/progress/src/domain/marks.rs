//! What the server did with a read mark (`READ-O7`, `READ-G6`).

/// The most marks of one batch.
pub const MARKS_PER_BATCH: usize = 100;

/// The most marks a run sends one at a time, so a backlog does not keep the turn for minutes.
pub const SINGLES_PER_RUN: usize = 50;

/// After this many refusals a mark stays on the device and is not sent, until the chapter is
/// marked again.
pub const MAX_REFUSALS: u32 = 5;

/// What one mark that was sent got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkOutcome {
    /// The server has it.
    Sent,
    /// The server will never take it: no such chapter, not one the reader may see, or not an id.
    Dropped,
    /// Refused, maybe not for ever: it counts one refusal.
    Refused,
}

/// The answer to a batch of marks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchAnswer {
    /// Per chapter the server named, in its order.
    Each(Vec<(gatuno_core::ChapterId, MarkOutcome)>),
    /// The whole batch was refused: every mark of it counts one refusal.
    Refused,
    /// The server does not have the route: api up to v2.7.0 answers 404, because
    /// `POST /chapters/:id/read` takes `batch` for an id (gatuno-manga/api#256). It says
    /// nothing of any mark.
    NoRoute,
}
