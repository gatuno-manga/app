//! What a change leaves in the log.

use std::fmt::{Debug, Write as _};
use std::sync::{Arc, Mutex};

use gatuno_app_lock::domain::{Change, ChangeError, Grace};
use gatuno_device::PromptOutcome;
use gatuno_session::Owner;
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::{Context, SubscriberExt as _};
use tracing_subscriber::{Layer, Registry};

use super::rig::{ANA, LOCK_ON, LOCKED, Rig, run};

/// Every field of every event.
#[derive(Clone, Default)]
struct Text(Arc<Mutex<String>>);

impl Visit for &Text {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        write!(self.0.lock().expect("text"), "{field}={value:?} ").expect("written");
    }
}

impl<S: Subscriber> Layer<S> for Text {
    fn on_event(&self, event: &Event<'_>, _context: Context<'_, S>) {
        event.record(&mut &*self);
    }
}

/// The one test of this binary that sets a subscriber: it sees what the others log too, which is
/// no harm, since nothing of any of them may show.
#[test]
fn a_change_logs_the_type_of_a_failure_and_no_value() {
    let text = Text::default();
    tracing::subscriber::set_global_default(Registry::default().with(text.clone())).expect("one");
    run(async {
        let rig = Rig::with(LOCKED);
        rig.sign_in(ANA);
        rig.port.answer(PromptOutcome::Failed);
        rig.port.answer(PromptOutcome::Success);
        let page = rig.lock.open_page();
        rig.secrets.fail_next_writes(Owner::Preferences, 1);
        let grace = page.change(Change::Grace(Grace::FifteenMinutes)).await;
        assert_eq!(grace, Err(ChangeError::NotSaved));
        page.change(Change::Lock(LOCK_ON))
            .await
            .expect("already on");
    });
    let logged = text.0.lock().expect("text").clone();
    assert!(logged.contains("ProtectedTransient"), "{logged}");
    for value in ["900", ANA, "lock_grace", "Fifteen"] {
        assert!(!logged.contains(value), "{value} in {logged}");
    }
}
