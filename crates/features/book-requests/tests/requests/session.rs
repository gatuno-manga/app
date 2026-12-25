//! The session: whose requests are shown, stored and deleted.

use std::sync::Arc;
use std::time::Duration;

use gatuno_book_requests::adapters::ServerRequests;
use gatuno_book_requests::domain::{
    BookRequest, Draft, Failure, FormState, Journal, Load, RequestId, Requests, Stage,
};
use gatuno_core::{Ask, ErrorCode, RequestScope};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::wiremock::{Request, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock};

use crate::common::{
    ANA, ANA_TOKEN, App, BRUNO, BRUNO_TOKEN, CREATE, MINE, closed_port, created, entries, entry,
    eventually, fill, held, listed, parts, run, serve_create, serve_list, serve_list_once, settled,
    sign_in, store, titles, until,
};

/// Waits until the owners of the saved rows are `wanted`.
async fn owned_by(app: &App, wanted: &[&str]) {
    eventually(async || {
        tokio::time::sleep(Duration::from_millis(10)).await;
        app.owners() == wanted
    })
    .await;
}

/// The requests of whoever asks.
fn own(request: &Request) -> ResponseTemplate {
    let bearer = request.headers["authorization"].to_str().expect("text");
    let user = if bearer.ends_with(BRUNO_TOKEN) {
        entry(BRUNO, 9)
    } else {
        entry(ANA, 1)
    };
    listed(&[user])
}

#[test]
fn a_sign_out_empties_the_open_screens_and_deletes_the_saved_requests() {
    run(async {
        let api = HttpMock::start().await;
        serve_list(&api, own).await;
        let app = App::on(&api);
        let (list, form) = (app.requests.open_list(), app.requests.open_form());
        fill(&form);
        settled(&list).await;
        assert_eq!(app.owners(), [ANA]);
        drop(app.session.detach());
        let guest = Load::Failed(Failure::Code(ErrorCode::Unauthorized));
        let state = until(list.watch(), |state| state.load == guest).await;
        assert!(state.requests.is_empty());
        until(form.watch(), |state| *state == FormState::empty()).await;
        owned_by(&app, &[]).await;
        list.refresh();
        list.retry();
        assert_eq!(api.request_count(MINE).await, 1);
    });
}

#[test]
fn another_user_gets_their_own_list_and_the_rows_of_the_first_are_gone() {
    run(async {
        let api = HttpMock::start().await;
        serve_list(&api, own).await;
        let app = App::on(&api);
        let list = app.requests.open_list();
        settled(&list).await;
        // No sign-out in between: the generation is the same and only the user differs.
        app.sign_in(BRUNO_TOKEN);
        until(list.watch(), |state| titles(state) == ["Book 9"]).await;
        owned_by(&app, &[BRUNO]).await;
        let ana = app.offline(Some(ANA_TOKEN)).requests.open_list();
        assert_eq!(settled(&ana).await.load, Load::Failed(Failure::Offline));
    });
}

#[test]
fn an_answer_asked_for_by_the_user_before_is_neither_shown_nor_stored() {
    run(async {
        let api = HttpMock::start().await;
        let (answer, hold) = held(listed(&entries(0..3)));
        serve_list_once(&api, answer).await;
        serve_list(&api, own).await;
        let app = App::on(&api);
        let list = app.requests.open_list();
        hold.arrived().await;
        app.sign_in(BRUNO_TOKEN);
        hold.release();
        let state = until(list.watch(), |state| !state.requests.is_empty()).await;
        assert_eq!(titles(&state), ["Book 9"]);
        assert_eq!(app.owners(), [BRUNO]);
    });
}

#[test]
fn a_creation_that_ends_after_a_change_of_user_reaches_nobody() {
    run(async {
        let api = HttpMock::start().await;
        let (answer, hold) = held(created());
        serve_create(&api, answer).await;
        serve_list(&api, own).await;
        let app = App::on(&api);
        let form = app.requests.open_form();
        fill(&form);
        form.submit();
        hold.arrived().await;
        app.sign_in(BRUNO_TOKEN);
        let emptied = until(form.watch(), |state| *state == FormState::empty()).await;
        assert_eq!(emptied.stage, Stage::NotReady);
        hold.release();
        let list = app.requests.open_list();
        assert_eq!(titles(&settled(&list).await), ["Book 9"]);
        assert_eq!(form.state(), FormState::empty());
        assert_eq!(app.owners(), [BRUNO]);
        form.submit();
        assert_eq!(api.request_count(CREATE).await, 1);
    });
}

#[test]
fn a_start_deletes_what_a_sign_out_that_did_not_finish_left() {
    run(async {
        let api = HttpMock::start().await;
        serve_list(&api, own).await;
        let app = App::on(&api);
        settled(&app.requests.open_list()).await;
        let database = Arc::clone(&app.database);
        let same = app.offline(Some(ANA_TOKEN));
        assert_eq!(settled(&same.requests.open_list()).await.requests.len(), 1);
        drop((app, same));
        let guest = App::start(&closed_port(), &database, None);
        owned_by(&guest, &[]).await;
    });
}

#[test]
fn a_start_as_another_user_deletes_the_rows_of_the_first() {
    run(async {
        let api = HttpMock::start().await;
        serve_list(&api, own).await;
        let app = App::on(&api);
        settled(&app.requests.open_list()).await;
        assert_eq!(app.owners(), [ANA]);
        let bruno = app.offline(Some(BRUNO_TOKEN));
        let state = settled(&bruno.requests.open_list()).await;
        assert_eq!(state.load, Load::Failed(Failure::Offline));
        assert!(state.requests.is_empty());
        owned_by(&bruno, &[]).await;
    });
}

#[test]
fn a_sign_out_during_a_submit_drops_it_and_empties_the_form() {
    run(async {
        let api = HttpMock::start().await;
        let (answer, hold) = held(created());
        serve_create(&api, answer).await;
        let app = App::on(&api);
        let form = app.requests.open_form();
        fill(&form);
        form.submit();
        hold.arrived().await;
        drop(app.session.detach());
        until(form.watch(), |state| *state == FormState::empty()).await;
        hold.release();
        // Nothing says that a dropped answer will not come, so this waits a little for it.
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(form.state(), FormState::empty());
        assert!(app.owners().is_empty());
        // The user back on the same device types a new form.
        app.sign_in(ANA_TOKEN);
        form.submit();
        assert_eq!(api.request_count(CREATE).await, 1);
    });
}

fn request(number: usize) -> BookRequest {
    let draft = Draft {
        title: format!("Book {number}"),
        url: "https://books.example".to_owned(),
        reason: None,
    };
    BookRequest::created(RequestId::new(&number.to_string()).expect("id"), draft)
}

async fn saved(port: &ServerRequests, scope: &RequestScope) -> Result<usize, Failure> {
    let since = Journal::default().mark();
    let page = port.page(scope, (1, since, Ask::Saved)).await;
    page.map(|page| page.requests.len())
}

/// After an offline sign-out the task that deletes the rows may run late. Here there is none at
/// all: the read alone must not answer with the requests of the user before.
#[test]
fn a_read_before_the_rows_are_deleted_answers_nothing_of_the_user_before() {
    run(async {
        let server = closed_port();
        let (session, http) = parts(&server, Arc::new(FakeSecretStore::new()), Some(ANA_TOKEN));
        let saved_in = (store(), Arc::clone(&session));
        let port = ServerRequests::new(http, saved_in, Arc::default());
        let ana = session.scope();
        port.save(&ana, &request(1));
        assert_eq!(saved(&port, &ana).await, Ok(1));
        drop(session.detach());
        assert_eq!(saved(&port, &ana).await, Err(Failure::Offline));
        port.save(&ana, &request(2));
        sign_in(&session, &server, ANA_TOKEN);
        let again = session.scope();
        assert_eq!(saved(&port, &again).await, Err(Failure::Offline));
        port.save(&again, &request(3));
        assert_eq!(saved(&port, &ana).await, Err(Failure::Offline));
        assert_eq!(saved(&port, &again).await, Ok(1));
    });
}

/// A server change moves the store directory away: nothing of the crate lives anywhere else.
#[test]
fn the_saved_requests_live_in_the_store_directory_only() {
    run(async {
        let api = HttpMock::start().await;
        serve_list(&api, own).await;
        let root = tempfile::tempdir().expect("directory");
        let directory = root.path().join("store");
        let sets = [gatuno_book_requests::BookRequests::set()];
        let database = Arc::new(Database::open(&directory, &sets).expect("store"));
        let app = App::start(&api.uri(), &database, Some(ANA_TOKEN));
        settled(&app.requests.open_list()).await;
        assert_eq!(app.owners(), [ANA]);
        drop((app, database));
        std::fs::rename(&directory, root.path().join("trash")).expect("moved");
        let fresh = Arc::new(Database::open(&directory, &sets).expect("store"));
        let next = App::start(&closed_port(), &fresh, Some(ANA_TOKEN));
        let state = settled(&next.requests.open_list()).await;
        assert_eq!(state.load, Load::Failed(Failure::Offline));
    });
}
