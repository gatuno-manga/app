//! The pure rules: every transition of the state machine, on no store and no disk.

#![cfg(test)]

use gatuno_downloads::{
    Change, Completeness, Event, Failure, Integrity, Progress, Queued, Refused, Request, State,
    Waiting, event, reconcile, request,
};

const HELD: State = State::Queued(Queued::Waiting(Waiting::UnmeteredNetwork));
const RUNNING: State = State::Running(Progress::EMPTY);
const FAILED: State = State::Failed(Failure::Server);

const EVERY_STATE: [State; 6] = [
    State::QUEUED,
    HELD,
    RUNNING,
    State::Paused,
    FAILED,
    State::Done,
];

fn set(state: State) -> Change {
    Change::Set(state)
}

#[test]
fn download_queues_a_chapter_with_no_record_and_never_touches_another() {
    assert_eq!(request(None, Request::Download), set(State::QUEUED));
    for state in EVERY_STATE {
        assert_eq!(request(Some(state), Request::Download), Change::Keep);
    }
}

#[test]
fn pause_stops_a_queued_or_running_chapter_and_keeps_the_rest() {
    for state in [State::QUEUED, HELD, RUNNING] {
        assert_eq!(request(Some(state), Request::Pause), set(State::Paused));
    }
    for state in [State::Paused, FAILED, State::Done] {
        assert_eq!(request(Some(state), Request::Pause), Change::Keep);
    }
    assert_eq!(request(None, Request::Pause), Change::Keep);
}

#[test]
fn resume_queues_a_paused_chapter_and_keeps_the_rest() {
    assert_eq!(
        request(Some(State::Paused), Request::Resume),
        set(State::QUEUED)
    );
    for state in [State::QUEUED, HELD, RUNNING, FAILED, State::Done] {
        assert_eq!(request(Some(state), Request::Resume), Change::Keep);
    }
    assert_eq!(request(None, Request::Resume), Change::Keep);
}

#[test]
fn retry_queues_a_failed_chapter_of_any_reason_and_keeps_the_rest() {
    for why in [
        Failure::SignInAgain,
        Failure::StorageFull,
        Failure::NotFound,
        Failure::NoAccess,
        Failure::TimedOut,
        Failure::Server,
        Failure::Unknown,
    ] {
        let failed = Some(State::Failed(why));
        assert_eq!(request(failed, Request::Retry), set(State::QUEUED));
    }
    for state in [State::QUEUED, HELD, RUNNING, State::Paused, State::Done] {
        assert_eq!(request(Some(state), Request::Retry), Change::Keep);
    }
}

#[test]
fn delete_removes_a_download_in_any_state() {
    for state in EVERY_STATE {
        assert_eq!(request(Some(state), Request::Delete), Change::Remove);
    }
    assert_eq!(request(None, Request::Delete), Change::Keep);
}

fn after(from: State, happened: Event) -> Result<State, Refused> {
    event(from, happened, Completeness::Complete)
}

#[test]
fn a_ready_chapter_starts_and_a_held_one_does_not() {
    assert_eq!(after(State::QUEUED, Event::Started), Ok(RUNNING));
    assert!(matches!(
        after(HELD, Event::Started),
        Err(Refused::Illegal { .. })
    ));
}

#[test]
fn a_running_chapter_advances_and_finishes() {
    let half = Progress::new(1, 2);
    assert_eq!(
        after(RUNNING, Event::Advanced(half)),
        Ok(State::Running(half))
    );
    assert_eq!(
        after(State::Running(half), Event::Finished),
        Ok(State::Done)
    );
}

#[test]
fn a_chapter_with_a_file_left_is_not_done() {
    let result = event(RUNNING, Event::Finished, Completeness::Incomplete);
    assert_eq!(result, Err(Refused::FilesIncomplete));
}

#[test]
fn an_active_chapter_fails_with_the_reason_given() {
    for from in [State::QUEUED, HELD, RUNNING] {
        let stopped = after(from, Event::Stopped(Failure::StorageFull));
        assert_eq!(stopped, Ok(State::Failed(Failure::StorageFull)));
    }
}

#[test]
fn an_active_chapter_waits_for_the_cause_and_leaves_it() {
    for from in [State::QUEUED, HELD, RUNNING] {
        let blocked = after(from, Event::Blocked(Waiting::Connection));
        assert_eq!(
            blocked,
            Ok(State::Queued(Queued::Waiting(Waiting::Connection)))
        );
    }
    let held = State::Queued(Queued::Waiting(Waiting::Connection));
    assert_eq!(after(held, Event::Unblocked), Ok(State::QUEUED));
}

#[test]
fn every_other_event_is_refused() {
    let events = [
        Event::Started,
        Event::Advanced(Progress::EMPTY),
        Event::Finished,
        Event::Stopped(Failure::Unknown),
        Event::Blocked(Waiting::Connection),
        Event::Unblocked,
    ];
    let finals = [State::Paused, FAILED, State::Done];
    let cases = finals
        .into_iter()
        .flat_map(|from| events.into_iter().map(move |happened| (from, happened)));
    for (from, happened) in cases {
        let refused = Err(Refused::Illegal {
            from,
            event: happened,
        });
        assert_eq!(after(from, happened), refused);
    }
}

#[test]
fn reconcile_pauses_a_broken_done_chapter_plans_a_running_one_again_and_keeps_the_rest() {
    assert_eq!(reconcile(State::Done, Integrity::Broken), State::Paused);
    assert_eq!(reconcile(State::Done, Integrity::Intact), State::Done);
    for active in [State::QUEUED, RUNNING] {
        assert_eq!(reconcile(active, Integrity::Intact), State::QUEUED);
        assert_eq!(reconcile(active, Integrity::Broken), State::QUEUED);
    }
    for kept in [State::Paused, FAILED, HELD] {
        assert_eq!(reconcile(kept, Integrity::Broken), kept);
    }
}

#[test]
fn progress_never_counts_more_files_than_planned() {
    let cut = Progress::new(5, 3);
    assert_eq!((cut.finished(), cut.planned()), (3, 3));
}
