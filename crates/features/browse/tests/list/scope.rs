//! The scope port over a real session.

use std::sync::Arc;
use std::time::Duration;

use gatuno_browse::adapters::SessionScope;
use gatuno_browse::domain::{Scope, Watcher};
use gatuno_core::UserId;
use gatuno_testkit::time::timeout;

use crate::common::{USER_A, USER_B, run};
use crate::rig::Rig;

/// The next user the watcher tells, `None` when it tells nothing.
async fn told(watcher: &mut Watcher<Option<UserId>>) -> Option<Option<UserId>> {
    let next = timeout(Duration::from_secs(1), watcher.changed()).await;
    next.ok().map(|user| user.expect("the session is alive"))
}

#[test]
fn the_watcher_tells_each_change_of_user_and_no_refresh_of_the_same_one() {
    run(async {
        let user = |text: &str| Some(UserId::new(text).expect("user"));
        let rig = Rig::on("http://localhost:1");
        let scope = SessionScope::new(Arc::clone(&rig.session));
        let mut watcher = scope.watch();
        rig.sign_in(USER_A, &[]);
        assert_eq!(told(&mut watcher).await, Some(user(USER_A)));
        rig.sign_in(USER_A, &["admin"]);
        assert_eq!(told(&mut watcher).await, None, "other roles, same user");
        rig.sign_in(USER_B, &[]);
        assert_eq!(told(&mut watcher).await, Some(user(USER_B)));
        rig.sign_out();
        assert_eq!(told(&mut watcher).await, Some(None));
    });
}

#[test]
fn the_scope_changes_with_the_user_and_with_a_sign_out_but_not_with_a_refresh() {
    run(async {
        let rig = Rig::on("http://localhost:1");
        let scope = SessionScope::new(Arc::clone(&rig.session));
        rig.sign_in(USER_A, &[]);
        let first = scope.current();
        rig.sign_in(USER_A, &["admin"]);
        assert!(first.is_current(&scope.current()));
        rig.sign_in(USER_B, &[]);
        assert!(!first.is_current(&scope.current()));
        rig.sign_out();
        rig.sign_in(USER_A, &[]);
        assert!(!first.is_current(&scope.current()), "a new session of A");
    });
}
