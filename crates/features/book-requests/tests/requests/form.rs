//! The form: what a submit sends, what it answers, and where a created request goes.

use std::time::Duration;

use gatuno_book_requests::FormScreen;
use gatuno_book_requests::domain::{
    Field, FieldState, FormState, ListState, Load, Moment, More, Refusal, Refusals, Source, Stage,
    Status, SubmitError,
};
use gatuno_core::ErrorCode;
use gatuno_testkit::HttpMock;
use gatuno_testkit::wiremock::ResponseTemplate;
use serde_json::{Value, json};

use crate::common::{
    ANA_TOKEN, App, CREATE, CREATED, MINE, answered, closed_port, created, entries, eventually,
    fill, held, listed, run, serve_create, serve_list, serve_list_once, settled, store, titles,
    until,
};

async fn submitted(form: &FormScreen) -> FormState {
    fill(form);
    form.submit();
    answered(form).await
}

async fn error_for(answer: ResponseTemplate) -> Option<SubmitError> {
    let api = HttpMock::start().await;
    serve_create(&api, answer).await;
    let app = App::on(&api);
    let state = submitted(&app.requests.open_form()).await;
    assert_eq!(state.stage, Stage::Ready);
    assert_eq!(state.title, "  Akira ");
    assert_eq!(state.url, " https://books.example/akira ");
    assert!(app.owners().is_empty());
    state.error
}

/// The 400 of the validation pipe.
fn refused(messages: &Value) -> ResponseTemplate {
    ResponseTemplate::new(400)
        .set_body_json(json!({"message": messages, "error": "Bad Request", "statusCode": 400}))
}

#[test]
fn a_submit_posts_the_trimmed_values_and_then_the_form_is_over() {
    run(async {
        let api = HttpMock::start().await;
        let (answer, hold) = held(created());
        serve_create(&api, answer).await;
        let form = App::on(&api).requests.open_form();
        assert_eq!(form.state(), FormState::empty());
        fill(&form);
        form.submit();
        assert_eq!(form.state().stage, Stage::Submitting);
        hold.arrived().await;
        hold.release();
        assert_eq!(answered(&form).await.stage, Stage::Sent);
        let sent = api.requests_to(CREATE).await;
        // The api forbids fields it does not know, and a null reason is not a string.
        let body: Value = serde_json::from_slice(&sent[0].body).expect("json");
        let wanted = json!({"title": "Akira", "url": "https://books.example/akira"});
        assert_eq!(body, wanted);
        assert_eq!(sent[0].headers["content-type"], "application/json");
    });
}

#[test]
fn a_reason_is_sent_when_there_is_one() {
    run(async {
        let api = HttpMock::start().await;
        serve_create(&api, created()).await;
        let form = App::on(&api).requests.open_form();
        form.set(Field::Reason, " It is \"good\" ");
        submitted(&form).await;
        let sent = api.requests_to(CREATE).await;
        let body: Value = serde_json::from_slice(&sent[0].body).expect("json");
        assert_eq!(body["reason"], "It is \"good\"");
    });
}

#[test]
fn submits_that_come_together_create_one_request() {
    run(async {
        let api = HttpMock::start().await;
        let (answer, hold) = held(created());
        serve_create(&api, answer).await;
        let form = App::on(&api).requests.open_form();
        fill(&form);
        form.submit();
        form.submit();
        hold.arrived().await;
        form.set(Field::Title, "Another");
        form.submit();
        hold.release();
        answered(&form).await;
        form.submit();
        form.set(Field::Title, "Another");
        form.submit();
        assert_eq!(form.state().stage, Stage::Sent);
        assert_eq!(form.state().title, "  Akira ");
        assert_eq!(api.request_count(CREATE).await, 1);
    });
}

#[test]
fn a_form_that_is_not_ready_sends_nothing() {
    run(async {
        let api = HttpMock::start().await;
        serve_create(&api, created()).await;
        let form = App::on(&api).requests.open_form();
        form.submit();
        form.set(Field::Title, "Akira");
        form.set(Field::Url, "books.example");
        form.submit();
        let state = form.state();
        assert_eq!(state.stage, Stage::NotReady);
        assert_eq!(state.title_state, FieldState::Valid);
        assert_eq!(state.url_state, FieldState::Invalid);
        assert_eq!(state.reason_state, FieldState::Empty);
        assert_eq!(api.request_count(CREATE).await, 0);
    });
}

#[test]
fn a_created_request_is_in_the_open_list_and_in_the_cache_with_no_refresh() {
    run(async {
        let api = HttpMock::start().await;
        serve_list(&api, listed(&entries(0..2))).await;
        serve_create(&api, created()).await;
        let app = App::on(&api);
        let list = app.requests.open_list();
        settled(&list).await;
        submitted(&app.requests.open_form()).await;
        let state = until(list.watch(), |state| state.requests.len() == 3).await;
        let first = &state.requests[0];
        assert_eq!(first.request_id.as_str(), CREATED);
        assert_eq!(first.title, "Akira");
        assert_eq!(first.url, "https://books.example/akira");
        assert_eq!(first.status, Status::Pending);
        assert_eq!(
            first.created_at,
            Some(Moment::from_millis(1_767_225_600_000))
        );
        assert_eq!(state.source, Some(Source::Server));
        assert_eq!(api.request_count(MINE).await, 1);
        let saved = settled(&app.offline(Some(ANA_TOKEN)).requests.open_list()).await;
        assert_eq!(titles(&saved), ["Akira", "Book 0", "Book 1"]);
    });
}

#[test]
fn offline_a_submit_fails_and_nothing_is_queued() {
    run(async {
        let app = App::start(&closed_port(), &store(), Some(ANA_TOKEN));
        let form = app.requests.open_form();
        let state = submitted(&form).await;
        assert_eq!(state.stage, Stage::Ready);
        assert_eq!(state.error, Some(SubmitError::Offline));
        assert!(app.owners().is_empty());
        // The next run, with a server, sends nothing by itself.
        let api = HttpMock::start().await;
        serve_list(&api, listed(&[])).await;
        let next = App::start(&api.uri(), &app.database, Some(ANA_TOKEN));
        let list = settled(&next.requests.open_list()).await;
        assert!(list.requests.is_empty());
        assert_eq!(api.request_count(CREATE).await, 0);
    });
}

#[test]
fn the_messages_of_the_validation_pipe_become_an_error_per_field() {
    run(async {
        let long = json!([
            "title must be shorter than or equal to 255 characters",
            "url must be a URL address",
            "reason must be shorter than or equal to 1000 characters",
        ]);
        let wanted = Refusals {
            title: Some(Refusal::TooLong),
            url: Some(Refusal::Invalid),
            reason: Some(Refusal::TooLong),
        };
        let error = error_for(refused(&long)).await;
        assert_eq!(error, Some(SubmitError::Refused(wanted)));
        let empty = json!(["url must be a URL address", "url should not be empty"]);
        let wanted = Refusals {
            url: Some(Refusal::Empty),
            ..Refusals::default()
        };
        let error = error_for(refused(&empty)).await;
        assert_eq!(error, Some(SubmitError::Refused(wanted)));
    });
}

#[test]
fn a_refusal_that_names_no_field_of_the_form_is_a_validation_error() {
    run(async {
        let validation = Some(SubmitError::Failed(ErrorCode::Validation));
        let answers = [
            refused(&json!(["titles should not exist"])),
            refused(&json!("Unexpected token in JSON")),
            ResponseTemplate::new(400),
            ResponseTemplate::new(422),
        ];
        let [unknown, one, blank, other] = answers.map(error_for);
        let found = [unknown.await, one.await, blank.await, other.await];
        assert_eq!(found, [validation; 4]);
    });
}

#[test]
fn every_other_answer_has_its_error() {
    run(async {
        let error = |status| error_for(ResponseTemplate::new(status));
        let failed = |code| Some(SubmitError::Failed(code));
        assert_eq!(error(403).await, Some(SubmitError::Forbidden));
        // A wait too long for the client, which else waits and sends the request again.
        let limited = ResponseTemplate::new(429).insert_header("retry-after-long", "60");
        let busy = failed(ErrorCode::TooManyRequests);
        assert_eq!(error_for(limited).await, busy);
        assert_eq!(error(500).await, failed(ErrorCode::ServerError));
        assert_eq!(error(504).await, Some(SubmitError::Unconfirmed));
        // A 2xx that is not the answer of the api.
        assert_eq!(error(200).await, Some(SubmitError::Unconfirmed));
    });
}

/// The user cannot know whether the server created it, so the open list looks.
#[test]
fn an_unconfirmed_submit_makes_the_open_list_load_again() {
    run(async {
        let api = HttpMock::start().await;
        serve_list_once(&api, listed(&entries(1..2))).await;
        serve_list(&api, listed(&entries(0..2))).await;
        serve_create(&api, ResponseTemplate::new(504)).await;
        let app = App::on(&api);
        let list = app.requests.open_list();
        settled(&list).await;
        let form = app.requests.open_form();
        submitted(&form).await;
        let state = until(list.watch(), |state| state.requests.len() == 2).await;
        assert_eq!(titles(&state), ["Book 0", "Book 1"]);
        // An edit takes the error away.
        form.set(Field::Reason, "again");
        assert_eq!(form.state().error, None);
    });
}

#[test]
fn a_closed_form_drops_its_request_and_takes_no_command() {
    run(async {
        let api = HttpMock::start().await;
        let (answer, hold) = held(created());
        serve_create(&api, answer).await;
        let app = App::on(&api);
        let form = app.requests.open_form();
        fill(&form);
        form.submit();
        hold.arrived().await;
        form.close();
        hold.release();
        let before = form.state();
        form.set(Field::Title, "Another");
        form.submit();
        // Nothing says that a dropped answer will not come, so this waits a little for it.
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(form.state(), before);
        assert!(app.owners().is_empty());
        assert_eq!(api.request_count(CREATE).await, 1);
    });
}

/// The server may have taken the request that the close dropped.
#[test]
fn a_form_closed_during_its_submit_makes_the_open_list_load_again() {
    run(async {
        let api = HttpMock::start().await;
        serve_list_once(&api, listed(&entries(1..2))).await;
        serve_list(&api, listed(&entries(0..2))).await;
        serve_create(&api, created().set_delay(Duration::from_secs(5))).await;
        let app = App::on(&api);
        let list = app.requests.open_list();
        settled(&list).await;
        let form = app.requests.open_form();
        fill(&form);
        form.submit();
        eventually(async || api.request_count(CREATE).await > 0).await;
        form.close();
        let state = until(list.watch(), |state| state.requests.len() == 2).await;
        assert_eq!(titles(&state), ["Book 0", "Book 1"]);
        // A form with nothing in flight asks for nothing.
        app.requests.open_form().close();
        settled(&list).await;
        assert_eq!(api.request_count(MINE).await, 2);
    });
}

/// The whole path of the 401: the client asks for a new token and the refresh fails for now.
#[test]
fn a_refresh_that_fails_for_now_is_no_unconfirmed_creation() {
    run(async {
        assert_eq!(
            error_for(ResponseTemplate::new(401)).await,
            Some(SubmitError::Failed(ErrorCode::Transient))
        );
    });
}

#[test]
fn a_creation_reloads_a_list_that_had_failed() {
    run(async {
        let api = HttpMock::start().await;
        serve_list_once(&api, ResponseTemplate::new(500)).await;
        serve_list(&api, listed(&entries(0..2))).await;
        serve_create(&api, created()).await;
        let app = App::on(&api);
        let list = app.requests.open_list();
        settled(&list).await;
        submitted(&app.requests.open_form()).await;
        let whole = |state: &ListState| state.requests.len() > 1;
        let state = until(list.watch(), whole).await;
        assert_eq!(state.source, Some(Source::Server));
        assert_eq!(state.load, Load::Ready(More::Exhausted));
    });
}
