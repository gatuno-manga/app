//! Tests of the `downloads` bindings: whose queue a run may continue.

use gatuno_core::UserId;

use super::Owner;

fn user(tail: char) -> UserId {
    UserId::new(&format!("123e4567-e89b-12d3-a456-42661417400{tail}")).expect("id")
}

#[test]
fn a_queue_that_ran_for_a_user_does_not_continue_as_a_guest_or_as_another_user() {
    let owner = Owner::default();
    assert!(owner.admit(Some(&user('1'))));
    assert!(owner.admit(Some(&user('1'))));
    assert!(!owner.admit(None));
    assert!(!owner.admit(Some(&user('2'))));
    assert!(owner.admit(Some(&user('1'))));
}

#[test]
fn a_guest_queue_is_adopted_by_the_user_who_signs_in() {
    let owner = Owner::default();
    assert!(owner.admit(None));
    assert!(owner.admit(Some(&user('1'))));
    assert!(!owner.admit(None));
}
