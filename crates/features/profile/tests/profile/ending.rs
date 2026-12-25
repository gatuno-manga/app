//! What ends an upload from outside: a sign-out, a change of user, and the close of the screen.

use gatuno_account::ImageKind;
use gatuno_profile::Screen;
use gatuno_profile::domain::{Admission, Identity, State, UploadId, UploadStatus};
use gatuno_testkit::HttpMock;
use gatuno_testkit::wiremock::ResponseTemplate;

use super::rig::{
    ANA, BRUNO, Hold, NEW, OLD, PNG, Picked, Rig, held, known, picked, profile, quiet, real,
    serve_upload, server, showing_ana, shows, until, uploaded, uploads,
};

const AVATAR: ImageKind = ImageKind::Avatar;

/// Ana's page with an avatar upload the server holds.
struct Flying {
    api: HttpMock,
    rig: Rig,
    screen: Screen,
    file: Picked,
    hold: Hold,
    upload: UploadId,
}

async fn flying(answer: ResponseTemplate) -> Flying {
    let api = server().await;
    let (answer, mut hold) = held(answer);
    serve_upload(&api, (ANA, AVATAR), answer).await;
    serve_upload(&api, (BRUNO, AVATAR), profile(BRUNO, NEW)).await;
    let (rig, screen) = showing_ana(&api).await;
    let file = picked(PNG);
    let upload = file.start(&screen, AVATAR);
    hold.arrived().await;
    Flying {
        api,
        rig,
        screen,
        file,
        hold,
        upload,
    }
}

#[test]
fn a_sign_out_during_an_upload_is_silent() {
    real(async {
        // An answer that would be a failure, were it not for the sign-out.
        let flight = flying(ResponseTemplate::new(403)).await;
        flight.rig.sign_out();
        let ended = |state: &State| state.avatar_ended == Some(flight.upload);
        until(&flight.screen, ended).await;
        let state = flight.screen.state();
        assert_eq!(state.identity, Identity::Guest);
        assert_eq!(state.avatar_upload, UploadStatus::Idle);
        flight.hold.open();
        quiet().await;
        assert_eq!(flight.screen.state().failure, None);
        // Ana signs in again: her page starts clean.
        flight.rig.sign_in(ANA);
        let state = shows(&flight.screen, &known(ANA, OLD)).await;
        let seen = (state.failure, state.avatar_upload);
        assert_eq!(seen, (None, UploadStatus::Idle));
        assert_eq!(flight.file.handles(), 0);
    });
}

#[test]
fn the_next_user_sees_neither_the_upload_nor_the_failure_of_the_one_before() {
    real(async {
        let flight = flying(profile(ANA, NEW)).await;
        flight.rig.sign_in(BRUNO);
        assert_eq!(flight.screen.state().avatar_upload, UploadStatus::Idle);
        // Bruno's own upload is not blocked by Ana's, and her late answer does not end it.
        flight.file.start(&flight.screen, AVATAR);
        flight.hold.open();
        let state = uploaded(&flight.screen).await;
        assert_eq!(state.failure, None);
        // The fetch `account` runs at a sign-in races this upload, so either avatar may show.
        let avatars = [known(BRUNO, NEW), known(BRUNO, OLD)];
        until(&flight.screen, |state| avatars.contains(&state.identity)).await;
        assert_eq!(uploads(&flight.api, AVATAR).await, 2);
    });
}

#[test]
fn a_failure_is_not_shown_to_the_next_user_nor_after_a_new_sign_in() {
    real(async {
        let api = server().await;
        serve_upload(&api, (ANA, AVATAR), ResponseTemplate::new(403)).await;
        let (rig, screen) = showing_ana(&api).await;
        let file = picked(PNG);
        file.start(&screen, AVATAR);
        assert!(uploaded(&screen).await.failure.is_some());
        rig.sign_in(BRUNO);
        assert_eq!(screen.state().failure, None);
        shows(&screen, &known(BRUNO, OLD)).await;
        rig.sign_in(ANA);
        assert_eq!(shows(&screen, &known(ANA, OLD)).await.failure, None);
    });
}

#[test]
fn closing_during_an_upload_ends_it_and_nothing_starts_any_more() {
    real(async {
        let flight = flying(ResponseTemplate::new(403)).await;
        flight.screen.close();
        let state = flight.screen.state();
        assert_eq!(state.avatar_ended, Some(flight.upload));
        assert_eq!(state.avatar_upload, UploadStatus::Idle);
        assert_eq!(flight.file.handles(), 0);
        flight.hold.open();
        assert_eq!(
            flight.file.upload(&flight.screen, AVATAR),
            Admission::Ignored
        );
        quiet().await;
        assert_eq!(flight.screen.state(), state, "no failure comes late");
        assert_eq!(uploads(&flight.api, AVATAR).await, 1);
    });
}
