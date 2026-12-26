//! `USER-C11`, `USER-C12`, `USER-O3`: each state of an upload.

use std::time::Duration;

use gatuno_account::ImageKind;
use gatuno_profile::Screen;
use gatuno_profile::domain::{
    Admission, Failure, FailureReason, Identity, State, UploadId, UploadStatus,
};
use gatuno_testkit::wiremock::ResponseTemplate;
use gatuno_testkit::{HttpMock, RefusedPort};

use super::rig::{
    ANA, Hold, NEW, OLD, PNG, Rig, fetched, held, known, picked, profile, quiet, real,
    serve_me_now, serve_upload, server, showing_ana, shows, until, uploaded, uploads,
};

const AVATAR: ImageKind = ImageKind::Avatar;
const BANNER: ImageKind = ImageKind::Banner;
const MEGABYTE: usize = 1024 * 1024;

const fn failed(kind: ImageKind, reason: FailureReason) -> Failure {
    Failure { kind, reason }
}

/// How long the avatar of [`slow_avatar`] takes: what a test does meanwhile has to fit, also on a
/// busy machine.
const A_WHILE: Duration = Duration::from_secs(3);

/// A server that answers an avatar with `avatar` after [`A_WHILE`], and takes a banner at once.
async fn slow_avatar(avatar: ResponseTemplate) -> HttpMock {
    let api = server().await;
    let later = avatar.set_delay(A_WHILE);
    serve_upload(&api, (ANA, AVATAR), later).await;
    serve_upload(&api, (ANA, BANNER), profile(ANA, NEW)).await;
    api
}

/// Waits until the server got the avatar.
async fn avatar_arrived(api: &HttpMock) {
    while uploads(api, AVATAR).await == 0 {
        quiet().await;
    }
}

#[test]
fn an_upload_marks_its_kind_and_a_second_pick_of_it_is_ignored() {
    real(async {
        let api = slow_avatar(profile(ANA, NEW)).await;
        let (_rig, screen) = showing_ana(&api).await;
        let file = picked(PNG);
        file.start(&screen, AVATAR);
        // Before anything ran: a double tap is seen by the second one.
        assert_eq!(file.upload(&screen, AVATAR), Admission::Ignored);
        let state = screen.state();
        assert_eq!(state.avatar_upload, UploadStatus::Uploading);
        assert_eq!(state.banner_upload, UploadStatus::Idle);
        assert_eq!(state.identity, known(ANA, OLD));
        assert_eq!(uploaded(&screen).await.identity, known(ANA, NEW));
        assert_eq!(uploads(&api, AVATAR).await, 1);
    });
}

#[test]
fn two_images_are_sent_one_after_the_other_and_both_are_uploading() {
    real(async {
        let api = slow_avatar(ResponseTemplate::new(403)).await;
        let (rig, screen) = showing_ana(&api).await;
        let file = picked(PNG);
        file.start(&screen, AVATAR);
        avatar_arrived(&api).await;
        // The other page of the same user, under another tab, waits for its turn too.
        let other = rig.profile.open();
        file.start(&other, BANNER);
        file.start(&screen, BANNER);
        quiet().await;
        let state = screen.state();
        let both = (state.avatar_upload, state.banner_upload);
        assert_eq!(both, (UploadStatus::Uploading, UploadStatus::Uploading));
        assert_eq!(uploads(&api, BANNER).await, 0);
        let state = uploaded(&screen).await;
        uploaded(&other).await;
        assert_eq!(uploads(&api, BANNER).await, 2);
        assert_eq!(state.identity, known(ANA, NEW));
        // The one that ended well does not take the message of the other away.
        let refused = failed(AVATAR, FailureReason::Forbidden);
        assert_eq!(state.failure, Some(refused));
    });
}

#[test]
fn an_upload_that_waits_for_its_turn_is_not_sent_after_a_sign_out() {
    real(leaving(Leave::SignOut));
}

#[test]
fn an_upload_that_waits_for_its_turn_is_not_sent_after_a_close() {
    real(leaving(Leave::Close));
}

/// A server that holds an avatar back until the test lets it go, and takes a banner.
async fn held_avatar() -> (HttpMock, Hold) {
    let api = server().await;
    let (answer, hold) = held(profile(ANA, NEW));
    serve_upload(&api, (ANA, AVATAR), answer).await;
    serve_upload(&api, (ANA, BANNER), profile(ANA, NEW)).await;
    (api, hold)
}

async fn leaving(leave: Leave) {
    let (api, mut hold) = held_avatar().await;
    let (rig, screen) = showing_ana(&api).await;
    let file = picked(PNG);
    file.start(&screen, AVATAR);
    hold.arrived().await;
    let waiting = file.start(&screen, BANNER);
    leave.run(&rig, &screen);
    ended_silently(&screen, waiting).await;
    hold.open();
    quiet().await;
    assert_eq!(uploads(&api, BANNER).await, 0);
}

async fn ended_silently(screen: &Screen, banner: UploadId) {
    let state = until(screen, |state| state.banner_ended == Some(banner)).await;
    assert_eq!(state.failure, None);
}

/// How a person leaves the page.
#[derive(Debug, Clone, Copy)]
enum Leave {
    SignOut,
    Close,
}

impl Leave {
    fn run(self, rig: &Rig, screen: &Screen) {
        match self {
            Self::SignOut => rig.sign_out(),
            Self::Close => screen.close(),
        }
    }
}

#[test]
fn each_upload_has_its_own_id_and_the_state_says_which_ended() {
    real(async {
        let api = server().await;
        let (answer, mut hold) = held(ResponseTemplate::new(403));
        serve_upload(&api, (ANA, AVATAR), answer).await;
        let (_rig, screen) = showing_ana(&api).await;
        let file = picked(PNG);
        let first = file.start(&screen, AVATAR);
        // Nothing has ended while the server holds its answer.
        hold.arrived().await;
        assert_eq!(screen.state().avatar_ended, None);
        hold.open();
        let one = until(&screen, |state| state.avatar_ended == Some(first)).await;
        let second = file.start(&screen, AVATAR);
        assert!(second > first);
        let two = until(&screen, |state| state.avatar_ended == Some(second)).await;
        assert_eq!(one.failure, Some(failed(AVATAR, FailureReason::Forbidden)));
        // The same failure twice: only the id makes the second state another one.
        assert_eq!(
            (one.failure, one.avatar_upload),
            (two.failure, two.avatar_upload)
        );
        assert_ne!(one, two);
        assert_eq!(two.banner_ended, None);
    });
}

#[test]
fn an_image_can_be_changed_again_after_an_upload_ended() {
    real(async {
        let api = server().await;
        serve_upload(&api, (ANA, AVATAR), profile(ANA, NEW)).await;
        let (_rig, screen) = showing_ana(&api).await;
        let file = picked(PNG);
        file.start(&screen, AVATAR);
        assert_eq!(uploaded(&screen).await.identity, known(ANA, NEW));
        file.start(&screen, AVATAR);
        assert_eq!(uploaded(&screen).await.identity, known(ANA, NEW));
        assert_eq!(uploads(&api, AVATAR).await, 2);
    });
}

/// The state after an upload of `bytes` as `kind` to a server that answers `status`, and how
/// many requests the server got for it.
async fn after(kind: ImageKind, bytes: &[u8], status: u16) -> (State, usize) {
    let api = server().await;
    serve_upload(&api, (ANA, kind), ResponseTemplate::new(status)).await;
    let (_rig, screen) = showing_ana(&api).await;
    let file = picked(bytes);
    file.start(&screen, kind);
    let state = uploaded(&screen).await;
    assert_eq!(file.handles(), 0, "no handle on the file is left open");
    (state, uploads(&api, kind).await)
}

#[test]
fn each_refusal_of_the_server_has_its_reason_and_the_old_image_stays() {
    let refusals = [
        (400, FailureReason::UnsupportedType),
        (413, FailureReason::TooLarge { limit_megabytes: 5 }),
        (403, FailureReason::Forbidden),
        (500, FailureReason::Unknown),
    ];
    for (status, reason) in refusals {
        let (state, sent) = real(after(AVATAR, PNG, status));
        assert_eq!(state.failure, Some(failed(AVATAR, reason)), "{status}");
        assert_eq!(state.identity, known(ANA, OLD));
        assert_eq!(sent, 1);
    }
}

#[test]
fn an_image_too_large_or_of_the_wrong_type_is_not_sent() {
    let mut large = PNG.to_vec();
    large.resize(10 * MEGABYTE + 1, 0);
    let limit = |limit_megabytes| FailureReason::TooLarge { limit_megabytes };
    let refused = [
        (AVATAR, large.as_slice(), limit(5)),
        (BANNER, large.as_slice(), limit(10)),
        (AVATAR, b"GIF89a, renamed", FailureReason::UnsupportedType),
        (BANNER, b"", FailureReason::UnsupportedType),
    ];
    for (kind, bytes, reason) in refused {
        let (state, sent) = real(after(kind, bytes, 200));
        assert_eq!((state.failure, sent), (Some(failed(kind, reason)), 0));
        assert_eq!(state.identity, known(ANA, OLD));
    }
}

#[test]
fn a_file_that_is_gone_is_an_unknown_failure() {
    real(async {
        let api = server().await;
        let (_rig, screen) = showing_ana(&api).await;
        let file = picked(PNG);
        std::fs::remove_file(&file.path).expect("removed");
        file.start(&screen, AVATAR);
        let state = uploaded(&screen).await;
        assert_eq!(state.failure, Some(failed(AVATAR, FailureReason::Unknown)));
        assert_eq!(uploads(&api, AVATAR).await, 0);
    });
}

#[test]
fn an_upload_offline_is_a_network_failure() {
    real(async {
        let port = RefusedPort::bind().expect("port");
        let screen = Rig::on(&port.uri(), Some(ANA)).profile.open();
        shows(&screen, &Identity::Unnamed).await;
        let file = picked(PNG);
        file.start(&screen, AVATAR);
        let state = uploaded(&screen).await;
        assert_eq!(state.failure, Some(failed(AVATAR, FailureReason::Network)));
        assert_eq!(state.identity, Identity::Unnamed);
    });
}

#[test]
fn a_failure_stays_until_the_next_upload_of_either_image_starts() {
    real(async {
        let api = server().await;
        serve_upload(&api, (ANA, AVATAR), ResponseTemplate::new(403)).await;
        serve_upload(&api, (ANA, BANNER), profile(ANA, NEW)).await;
        let (_rig, screen) = showing_ana(&api).await;
        let file = picked(PNG);
        file.start(&screen, AVATAR);
        let state = uploaded(&screen).await;
        assert_eq!(
            state.failure,
            Some(failed(AVATAR, FailureReason::Forbidden))
        );
        file.start(&screen, BANNER);
        assert_eq!(screen.state().failure, None);
        assert_eq!(uploaded(&screen).await.failure, None);
    });
}

#[test]
fn a_guest_uploads_nothing_and_sees_no_failure() {
    real(async {
        let api = server().await;
        let screen = Rig::on(&api.uri(), None).profile.open();
        let before = screen.state();
        let file = picked(PNG);
        assert_eq!(file.upload(&screen, AVATAR), Admission::Ignored);
        quiet().await;
        assert_eq!(screen.state(), before);
        assert_eq!(uploads(&api, AVATAR).await, 0);
    });
}

#[test]
fn a_refresh_that_ends_after_an_upload_does_not_bring_the_old_image_back() {
    real(async {
        let api = server().await;
        let (rig, first) = showing_ana(&api).await;
        drop(first);
        let later = profile(ANA, OLD).set_delay(Duration::from_secs(1));
        serve_me_now(&api, ANA, later).await;
        serve_upload(&api, (ANA, AVATAR), profile(ANA, NEW)).await;
        let screen = rig.profile.open();
        fetched(&api, 1).await;
        let file = picked(PNG);
        file.start(&screen, AVATAR);
        assert_eq!(uploaded(&screen).await.identity, known(ANA, NEW));
        tokio::time::sleep(Duration::from_millis(1300)).await;
        assert_eq!(screen.state().identity, known(ANA, NEW));
    });
}
