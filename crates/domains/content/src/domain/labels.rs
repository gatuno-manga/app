//! The port of the tag list and the author list.

use crate::domain::book::Named;
use crate::domain::error::ContentError;
use crate::domain::page::Loaded;
use crate::domain::ports::PortFuture;

/// The tag list and the author list on the server and in the cache: the options of the filters
/// of the book list.
pub trait LabelRepository: std::fmt::Debug + Send + Sync {
    /// Fetches the tag list and stores it; when the server cannot be reached, answers the list
    /// stored by the last fetch.
    fn tags(&self) -> PortFuture<'_, Result<Loaded<Vec<Named>>, ContentError>>;

    /// Fetches the author list and stores it; when the server cannot be reached, answers the
    /// list stored by the last fetch.
    fn authors(&self) -> PortFuture<'_, Result<Loaded<Vec<Named>>, ContentError>>;
}
