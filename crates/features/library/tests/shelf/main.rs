//! The downloads page (#986): what it says of the records, over pure values (`page`, `order`); its
//! object over scripted ports, where the order of events is the test's (`screen`); and over the
//! real `downloads`, `content` and `session` on an in-memory store (`real`).

#![cfg(test)]

pub mod fakes;
pub mod order;
pub mod page;
pub mod real;
pub mod screen;
