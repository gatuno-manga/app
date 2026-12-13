//! The composition order: by tier, then by the same-tier edges, then by name.

use std::collections::HashSet;

use crate::{MigrationSet, StoreError, Tier};

/// Sorts the sets into the order they migrate in.
///
/// The order depends only on the sets, never on the order they are passed in: sets sort by
/// (tier, name), then the first set whose `after` entries are all placed goes next. An
/// `after` entry must name a set of the same tier in the list.
///
/// # Errors
///
/// [`StoreError::DuplicateSet`], [`StoreError::UnknownDependency`] or
/// [`StoreError::CyclicDependency`].
pub fn composition_order(sets: &[MigrationSet]) -> Result<Vec<MigrationSet>, StoreError> {
    let mut remaining = sets.to_vec();
    remaining.sort_by_key(|set| (set.tier(), set.name()));
    check_names(&remaining)?;
    sets.iter().try_for_each(|set| check_edges(set, sets))?;
    place(remaining)
}

fn place(mut remaining: Vec<MigrationSet>) -> Result<Vec<MigrationSet>, StoreError> {
    let mut placed: Vec<MigrationSet> = Vec::with_capacity(remaining.len());
    while !remaining.is_empty() {
        let ready = remaining
            .iter()
            .position(|set| is_ready(set, &placed))
            .ok_or(StoreError::CyclicDependency)?;
        placed.push(remaining.remove(ready));
    }
    Ok(placed)
}

fn is_ready(set: &MigrationSet, placed: &[MigrationSet]) -> bool {
    set.after()
        .iter()
        .all(|name| placed.iter().any(|done| done.name() == *name))
}

fn check_names(sets: &[MigrationSet]) -> Result<(), StoreError> {
    let mut seen = HashSet::new();
    sets.iter()
        .find(|set| !seen.insert(set.name()))
        .map_or(Ok(()), |set| {
            Err(StoreError::DuplicateSet { set: set.name() })
        })
}

fn has_set(sets: &[MigrationSet], name: &str, tier: Tier) -> bool {
    sets.iter()
        .any(|other| other.name() == name && other.tier() == tier)
}

fn check_edges(set: &MigrationSet, sets: &[MigrationSet]) -> Result<(), StoreError> {
    set.after()
        .iter()
        .find(|name| !has_set(sets, name, set.tier()))
        .map_or(Ok(()), |after| {
            Err(StoreError::UnknownDependency {
                set: set.name(),
                after,
            })
        })
}
