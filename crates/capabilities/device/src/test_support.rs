//! A seam to hold the end of a prompt halfway (#591).

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};

/// The far side of [`HeldClosing`].
#[derive(Debug)]
struct Hold {
    reached: Sender<()>,
    go_on: Receiver<()>,
}

/// Where a prompt that ends waits, when a test holds it.
#[derive(Debug, Default)]
pub struct Closing(Mutex<Option<Hold>>);

impl Closing {
    /// Holds the next prompt that ends.
    pub fn hold(&self) -> HeldClosing {
        let (reached, is_reached) = channel();
        let (release, go_on) = channel();
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Hold { reached, go_on });
        HeldClosing {
            reached: is_reached,
            release,
        }
    }

    /// Waits while a test holds this prompt; returns at once otherwise.
    pub fn wait(&self) {
        let held = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
        held.into_iter().for_each(Hold::pause);
    }
}

impl Hold {
    /// A test that went away lets the prompt end.
    fn pause(self) {
        self.reached.send(()).unwrap_or_default();
        self.go_on.recv().unwrap_or_default();
    }
}

/// The end of a prompt, held halfway. Dropping it lets the prompt end.
#[derive(Debug)]
pub struct HeldClosing {
    /// Told when the prompt is there.
    pub reached: Receiver<()>,
    /// Lets it end.
    pub release: Sender<()>,
}
