//! What the open screens share: the journal of the creations, and the way to the open lists.

use std::sync::{Arc, Mutex, PoisonError};

use gatuno_core::RequestScope;
use tokio::sync::mpsc;

use crate::domain::{BookRequest, Journal};

/// What an open list is told.
#[derive(Debug, Clone)]
pub(super) enum Order {
    /// Load the next page.
    LoadMore,
    /// Load again from page 1, unless page 1 is loading.
    Refresh,
    /// Load again what failed.
    Retry,
    /// A request was created under a scope.
    Created(RequestScope, BookRequest),
    /// The server may hold a request no answer told of: what is loading may not have it either.
    Reload,
}

/// The way to one list. A closed list ignores it.
pub(super) type Orders = mpsc::UnboundedSender<Order>;

/// The journal and the open lists.
#[derive(Debug)]
pub struct Hub {
    pub(super) journal: Arc<Journal>,
    lists: Mutex<Vec<Orders>>,
}

impl Hub {
    /// A hub with no open list.
    #[must_use]
    pub const fn new(journal: Arc<Journal>) -> Self {
        Self {
            journal,
            lists: Mutex::new(Vec::new()),
        }
    }

    /// Adds a list that opened.
    pub(super) fn join(&self, orders: Orders) {
        let mut lists = self.lists.lock().unwrap_or_else(PoisonError::into_inner);
        lists.retain(|list| !list.is_closed());
        lists.push(orders);
    }

    /// Tells every open list.
    pub(super) fn tell(&self, order: &Order) {
        let mut lists = self.lists.lock().unwrap_or_else(PoisonError::into_inner);
        lists.retain(|list| list.send(order.clone()).is_ok());
    }
}
