//! The actions. A command, on the main thread, changes memory and hands an order over; the task here
//! carries the orders out one after the other, also when the page closes meanwhile: a delete is the
//! user's and not the page's.

use std::sync::Arc;

use gatuno_core::{BookId, RequestScope, UserId};
use gatuno_downloads::Request;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::application::shared::{Inner, Shared};
use crate::domain::{Notice, Order};

/// Carries the orders out until the page is closed and the last one is done.
pub(super) async fn serve(shared: Arc<Shared>, mut orders: UnboundedReceiver<Order>) {
    while let Some(order) = orders.recv().await {
        let user = order.scope.user_id().cloned();
        match shared.ports.shelf.apply(order).await {
            0 => (),
            chapters => shared.update(|inner| tell(inner, (user.as_ref(), chapters))),
        }
    }
}

/// Keeps the notice of an order for who asked it: nothing of it is told to a user who came meanwhile.
fn tell(inner: &mut Inner, (user, chapters): (Option<&UserId>, u32)) {
    let shown = inner.scope.as_ref().map(RequestScope::user_id);
    inner.notice = (shown == Some(user)).then_some(Notice::Incomplete { chapters });
}

/// Hands an order over for what is shown, held to the session it was read in; nothing while
/// nothing is shown. It is noted here and not when it is carried out, so a pause or a delete stops
/// at once what was asked to be queued before, by any screen.
pub(super) fn act(shared: &Shared, asked: Request, book: Option<BookId>) {
    shared.update(|inner| give(shared, inner, (asked, book)));
}

fn give(shared: &Shared, inner: &mut Inner, (asked, book): (Request, Option<BookId>)) {
    let (Some(scope), Some(orders)) = (inner.scope.clone(), inner.orders.as_ref()) else {
        return;
    };
    let order = Order {
        intent: shared.ports.shelf.begin(asked, book.as_ref()),
        scope,
        asked,
        book,
    };
    // The receiver lives as long as a sender does.
    let _sent = orders.send(order);
    inner.notice = None;
}
