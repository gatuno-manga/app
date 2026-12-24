use std::future::{pending, ready};
use std::sync::Arc;
use std::sync::Barrier;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

use crate::operations::{Cancelled, Operations, Registration};

fn poll_once<F: std::future::Future>(future: std::pin::Pin<&mut F>) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(Waker::noop()))
}

#[test]
fn finished_work_returns_its_output() {
    let operations = Arc::new(Operations::<u8>::default());
    let registration = operations.register(&1);
    let mut run = std::pin::pin!(registration.run(ready(7)));
    assert_eq!(poll_once(run.as_mut()), Poll::Ready(Ok(7)));
}

#[test]
fn a_cancel_stops_waiting_work_and_only_its_scope() {
    let operations = Arc::new(Operations::<u8>::default());
    let first = operations.register(&1);
    let other = operations.register(&2);
    let mut run = std::pin::pin!(first.run(pending::<()>()));
    assert_eq!(poll_once(run.as_mut()), Poll::Pending);
    operations.cancel(&1);
    assert_eq!(poll_once(run.as_mut()), Poll::Ready(Err(Cancelled)));
    assert!(first.is_cancelled() && !other.is_cancelled());
}

#[test]
fn a_registration_after_a_cancel_is_not_stopped() {
    let operations = Arc::new(Operations::<u8>::default());
    let old = operations.register(&1);
    operations.cancel(&1);
    let later = operations.register(&1);
    assert!(old.is_cancelled() && !later.is_cancelled());
    drop(old);
    operations.cancel(&1);
    assert!(later.is_cancelled());
}

struct Counting(AtomicUsize);

impl Wake for Counting {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn counting() -> (Arc<Counting>, Waker) {
    let count = Arc::new(Counting(AtomicUsize::new(0)));
    (Arc::clone(&count), Waker::from(count))
}

fn polled<F: std::future::Future>(future: std::pin::Pin<&mut F>, waker: &Waker) -> Poll<F::Output> {
    future.poll(&mut Context::from_waker(waker))
}

#[test]
fn a_cancel_wakes_the_waiting_task_once() {
    let operations = Arc::new(Operations::<u8>::default());
    let registration = operations.register(&1);
    let (count, waker) = counting();
    let mut run = std::pin::pin!(registration.run(pending::<()>()));
    assert_eq!(polled(run.as_mut(), &waker), Poll::Pending);
    operations.cancel(&1);
    assert_eq!(count.0.load(Ordering::SeqCst), 1);
    assert_eq!(polled(run.as_mut(), &waker), Poll::Ready(Err(Cancelled)));
    assert_eq!(count.0.load(Ordering::SeqCst), 1);
}

#[test]
fn only_the_latest_waker_of_a_task_is_woken_and_kept() {
    let operations = Arc::new(Operations::<u8>::default());
    let registration = operations.register(&1);
    let ((old, old_waker), (new, new_waker)) = (counting(), counting());
    let mut run = std::pin::pin!(registration.run(pending::<()>()));
    assert_eq!(polled(run.as_mut(), &old_waker), Poll::Pending);
    assert_eq!(polled(run.as_mut(), &new_waker), Poll::Pending);
    assert_eq!(registration.cancelled.waiting_len(), 1);
    drop(old_waker);
    assert_eq!(Arc::strong_count(&old), 1);
    operations.cancel(&1);
    assert_eq!(old.0.load(Ordering::SeqCst), 0);
    assert_eq!(new.0.load(Ordering::SeqCst), 1);
}

fn short_operation(pinned: &Registration<u8>) {
    let (_, task_waker) = counting();
    let mut run = std::pin::pin!(pinned.run(pending::<()>()));
    assert_eq!(polled(run.as_mut(), &task_waker), Poll::Pending);
}

#[test]
fn short_operations_on_a_pinned_scope_leave_no_wakers_behind() {
    let operations = Arc::new(Operations::<u8>::default());
    let pinned = operations.register(&1);
    (0..500).for_each(|_| short_operation(&pinned));
    assert_eq!(pinned.cancelled.waiting_len(), 0);
    let (_, waker) = counting();
    {
        let mut run = std::pin::pin!(pinned.run(pending::<()>()));
        assert_eq!(polled(run.as_mut(), &waker), Poll::Pending);
        assert_eq!(pinned.cancelled.waiting_len(), 1);
    }
    assert_eq!(pinned.cancelled.waiting_len(), 0);
}

#[test]
fn a_cancel_before_the_first_poll_wins_over_ready_work() {
    let operations = Arc::new(Operations::<u8>::default());
    let registration = operations.register(&1);
    operations.cancel(&1);
    let mut run = std::pin::pin!(registration.run(ready(7)));
    assert_eq!(poll_once(run.as_mut()), Poll::Ready(Err(Cancelled)));
}

struct Thread(std::thread::Thread);

impl Wake for Thread {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

fn cancel_after(
    operations: &Arc<Operations<u8>>,
    barrier: &Arc<Barrier>,
) -> std::thread::JoinHandle<()> {
    let (operations, barrier) = (Arc::clone(operations), Arc::clone(barrier));
    std::thread::spawn(move || {
        barrier.wait();
        operations.cancel(&1);
    })
}

/// Polls; when pending, parks until a wake-up (or 50 ms) so that a lost one is not a hang.
fn step_or_park(
    run: std::pin::Pin<&mut impl std::future::Future<Output = Result<(), Cancelled>>>,
    waker: &Waker,
) -> Option<Result<(), Cancelled>> {
    let polled = polled(run, waker);
    polled
        .is_pending()
        .then(|| std::thread::park_timeout(Duration::from_millis(50)));
    match polled {
        Poll::Ready(done) => Some(done),
        Poll::Pending => None,
    }
}

/// One round: the task polls while another thread cancels; it must end `Cancelled`.
fn race_round() -> Option<Result<(), Cancelled>> {
    let operations = Arc::new(Operations::<u8>::default());
    let registration = operations.register(&1);
    let barrier = Arc::new(Barrier::new(2));
    let canceller = cancel_after(&operations, &barrier);
    let waker = Waker::from(Arc::new(Thread(std::thread::current())));
    let mut run = std::pin::pin!(registration.run(pending::<()>()));
    barrier.wait();
    // 200 parks of at most 50 ms: a lost wake-up shows as `None` after about ten seconds.
    let outcome = (0..200).find_map(|_| step_or_park(run.as_mut(), &waker));
    canceller.join().unwrap();
    outcome
}

#[test]
fn a_cancel_racing_a_poll_is_never_lost() {
    (0..3000).for_each(|_| assert_eq!(race_round(), Some(Err(Cancelled))));
}
