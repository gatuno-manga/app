//! The avatar and banner uploads (`USER-C9`, `USER-C10`, `USER-G2`), over the real
//! `gatuno-http` and `gatuno-session` on `HttpMock`.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gatuno_account::{ImageKind, Profile, ProfileState, UploadError};
use gatuno_testkit::block_on;
use gatuno_testkit::wiremock::{Request, ResponseTemplate};
use tempfile::TempDir;

use common::{
    ANA, ANA_TOKEN, AVATAR, AVATAR_URL, BANNER, Hold, PROFILE, Rig, ana, ana_json,
    ana_json_with_avatar, ana_with_avatar, get, held, patch, serve, server, shows, signed_in,
    started, store, taken,
};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\npixels";
const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, b'p', b'i', b'x', b'e', b'l', b's'];
const NEW_AVATAR: &str = "https://cdn.example/ana-2.png";
const MEGABYTE: usize = 1024 * 1024;

/// A file of the test, in its own directory.
struct Picked {
    _directory: TempDir,
    path: PathBuf,
}

fn picked(name: &str, bytes: &[u8]) -> Picked {
    let directory = TempDir::new().expect("directory");
    let path = directory.path().join(name);
    std::fs::write(&path, bytes).expect("written");
    Picked {
        _directory: directory,
        path,
    }
}

/// A file that starts as a PNG and is `length` bytes long.
fn png_of(length: usize) -> Picked {
    let mut bytes = PNG.to_vec();
    bytes.resize(length, 0);
    picked("large.png", &bytes)
}

/// A rig that shows Ana, on a server that answers `answer` to both uploads.
async fn showing_ana(answer: ResponseTemplate) -> Rig {
    let api = server().await;
    serve(&api, get(PROFILE), taken(&ana_json())).await;
    serve(&api, patch(AVATAR), answer.clone()).await;
    serve(&api, patch(BANNER), answer).await;
    let rig = Rig::on(api, Some(ANA_TOKEN));
    assert!(shows(&rig.account, &signed_in(ANA, Some(ana()))).await);
    rig
}

/// What an upload of `file` answers on a server that would take it, how many requests other
/// than a `GET` the server got, and the avatar that shows afterwards.
async fn refused_before_sending(
    kind: ImageKind,
    file: &Path,
) -> (Option<UploadError>, usize, Option<String>) {
    let rig = showing_ana(taken(&ana_json_with_avatar(NEW_AVATAR))).await;
    let refused = rig.account.upload(kind, file).await.err();
    let shown = rig.account.profile().current();
    let avatar = shown.profile().and_then(|known| known.avatar_url.clone());
    (refused, rig.writes().await, avatar)
}

/// The outcome of an upload that was refused with `reason` before anything was sent: the old
/// avatar stays.
fn unsent(reason: UploadError) -> (Option<UploadError>, usize, Option<String>) {
    (Some(reason), 0, Some(AVATAR_URL.to_owned()))
}

#[test]
fn a_text_file_renamed_to_png_is_an_unsupported_type_and_nothing_is_sent() {
    let file = picked("holiday.png", b"this is plain text, whatever the name says");
    let seen = block_on(refused_before_sending(ImageKind::Avatar, &file.path));
    assert_eq!(seen.expect("runtime"), unsent(UploadError::UnsupportedType));
}

#[test]
fn an_empty_file_is_an_unsupported_type() {
    let file = picked("empty.jpg", b"");
    let seen = block_on(refused_before_sending(ImageKind::Banner, &file.path));
    assert_eq!(seen.expect("runtime"), unsent(UploadError::UnsupportedType));
}

#[test]
fn an_avatar_over_five_megabytes_fails_with_its_limit_and_nothing_is_sent() {
    let file = png_of(5 * MEGABYTE + 1);
    let seen = block_on(refused_before_sending(ImageKind::Avatar, &file.path));
    let too_large = UploadError::TooLarge { limit_megabytes: 5 };
    assert_eq!(seen.expect("runtime"), unsent(too_large));
}

#[test]
fn a_banner_over_ten_megabytes_fails_with_its_limit_and_nothing_is_sent() {
    let file = png_of(10 * MEGABYTE + 1);
    let seen = block_on(refused_before_sending(ImageKind::Banner, &file.path));
    let too_large = UploadError::TooLarge {
        limit_megabytes: 10,
    };
    assert_eq!(seen.expect("runtime"), unsent(too_large));
}

#[test]
fn a_file_that_cannot_be_read_is_an_unknown_failure_and_nothing_is_sent() {
    let directory = TempDir::new().expect("directory");
    let missing = directory.path().join("gone.png");
    let seen = block_on(refused_before_sending(ImageKind::Avatar, &missing));
    assert_eq!(seen.expect("runtime"), unsent(UploadError::Unknown));
}

/// What one upload sent: the route, the content type and the body.
type Sent = (String, String, Vec<u8>);

fn sent_of(request: &Request) -> Sent {
    let content_type = request.headers.get("content-type");
    let content_type = content_type.and_then(|value| value.to_str().ok());
    (
        request.url.path().to_owned(),
        content_type.unwrap_or_default().to_owned(),
        request.body.clone(),
    )
}

/// Every upload the server got.
async fn uploads(rig: &Rig) -> Vec<Sent> {
    let mut found = rig.requests("PATCH", AVATAR).await;
    found.extend(rig.requests("PATCH", BANNER).await);
    found.iter().map(sent_of).collect()
}

/// A start of the app over the cache of `rig`, with no server to answer. The fetch of a
/// sign-in would otherwise race the read of the state, and the mock server still gives the
/// old avatar for a `GET`: what shows is the cache alone.
fn restarted_offline(rig: &Rig) -> (Arc<gatuno_session::Session>, gatuno_account::Account) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("port");
    let server = format!("http://{}", listener.local_addr().expect("address"));
    drop(listener);
    started(&server, &rig.database, Some(ANA_TOKEN))
}

/// Uploads `file` on a server that answers a new avatar: the profile the upload answers, what
/// was sent, whether the new profile shows, and what a later start shows from the cache.
async fn accepted(kind: ImageKind, file: &Path) -> (Profile, Vec<Sent>, bool, ProfileState) {
    let rig = showing_ana(taken(&ana_json_with_avatar(NEW_AVATAR))).await;
    let answered = rig.account.upload(kind, file).await.expect("uploaded");
    let shown = shows(&rig.account, &signed_in(ANA, Some(answered.clone()))).await;
    let (_session, later) = restarted_offline(&rig);
    (
        answered,
        uploads(&rig).await,
        shown,
        later.profile().current(),
    )
}

/// The one request of an accepted upload: one part named `file`, named and typed after what
/// the bytes are.
fn one_part(route: &str, (name, media_type): (&str, &str), bytes: &[u8]) -> Vec<Sent> {
    let head = format!(
        "--gatuno-upload-boundary-0\r\nContent-Disposition: form-data; name=\"file\"; \
         filename=\"{name}\"\r\nContent-Type: {media_type}\r\n\r\n"
    );
    let tail = b"\r\n--gatuno-upload-boundary-0--\r\n";
    let body = [head.as_bytes(), bytes, tail].concat();
    let content_type = "multipart/form-data; boundary=gatuno-upload-boundary-0";
    vec![(route.to_owned(), content_type.to_owned(), body)]
}

#[test]
fn an_avatar_goes_to_its_route_as_a_multipart_file_and_updates_the_profile() {
    // The name says nothing: the type is read from the bytes.
    let file = picked("photo.bin", JPEG);
    let seen = block_on(accepted(ImageKind::Avatar, &file.path)).expect("runtime");
    let (answered, sent, shown, later) = seen;
    let updated = ana_with_avatar(NEW_AVATAR);
    assert_eq!(answered, updated);
    assert_eq!(sent, one_part(AVATAR, ("avatar.jpg", "image/jpeg"), JPEG));
    assert!(shown);
    assert_eq!(later, signed_in(ANA, Some(updated)));
}

#[test]
fn a_banner_goes_to_its_own_route() {
    let file = picked("banner.png", PNG);
    let seen = block_on(accepted(ImageKind::Banner, &file.path)).expect("runtime");
    assert_eq!(seen.1, one_part(BANNER, ("banner.png", "image/png"), PNG));
    assert!(seen.2);
}

/// How many uploads the server got for a file of exactly `length` bytes, when it was taken.
async fn sent_at(kind: ImageKind, length: usize) -> Option<usize> {
    let file = png_of(length);
    let rig = showing_ana(taken(&ana_json_with_avatar(NEW_AVATAR))).await;
    let answered = rig.account.upload(kind, &file.path).await.ok()?;
    (answered == ana_with_avatar(NEW_AVATAR)).then_some(uploads(&rig).await.len())
}

#[test]
fn a_file_of_exactly_the_limit_is_sent() {
    let avatar = block_on(sent_at(ImageKind::Avatar, 5 * MEGABYTE)).expect("runtime");
    let banner = block_on(sent_at(ImageKind::Banner, 10 * MEGABYTE)).expect("runtime");
    assert_eq!((avatar, banner), (Some(1), Some(1)));
}

/// What an upload answers when the server refuses it with `status`, and the avatar that shows
/// afterwards.
async fn refused_with(status: u16) -> (Option<UploadError>, ProfileState) {
    let rig = showing_ana(ResponseTemplate::new(status)).await;
    let file = picked("avatar.png", PNG);
    let refused = rig
        .account
        .upload(ImageKind::Avatar, &file.path)
        .await
        .err();
    (refused, rig.account.profile().current())
}

#[test]
fn each_refusal_of_the_server_has_its_typed_failure_and_the_old_image_stays() {
    let seen = [400, 413, 403, 500].map(|status| block_on(refused_with(status)).expect("runtime"));
    let old = signed_in(ANA, Some(ana()));
    let reasons = [
        UploadError::UnsupportedType,
        UploadError::TooLarge { limit_megabytes: 5 },
        UploadError::Forbidden,
        UploadError::Unknown,
    ];
    assert_eq!(seen, reasons.map(|reason| (Some(reason), old.clone())));
}

/// What an upload answers when the server cannot be reached.
async fn unreachable() -> Option<UploadError> {
    let listener = TcpListener::bind("127.0.0.1:0").expect("port");
    let server = format!("http://{}", listener.local_addr().expect("address"));
    drop(listener);
    let (_session, account) = started(&server, &store(), Some(ANA_TOKEN));
    let file = picked("avatar.png", PNG);
    account.upload(ImageKind::Avatar, &file.path).await.err()
}

#[test]
fn a_server_that_cannot_be_reached_is_a_network_failure() {
    assert_eq!(
        block_on(unreachable()).expect("runtime"),
        Some(UploadError::Network)
    );
}

/// What an upload answers a guest, and how many requests other than a `GET` were sent.
async fn as_a_guest() -> (Option<UploadError>, usize) {
    let rig = Rig::on(server().await, None);
    let file = picked("avatar.png", PNG);
    let refused = rig
        .account
        .upload(ImageKind::Avatar, &file.path)
        .await
        .err();
    (refused, rig.writes().await)
}

#[test]
fn a_guest_uploads_nothing() {
    let seen = block_on(as_a_guest()).expect("runtime");
    assert_eq!(seen, (Some(UploadError::SignedOut), 0));
}

/// A rig that shows Ana, on a server that holds the answer to an avatar upload back.
async fn with_held_uploads() -> (Arc<Rig>, Hold) {
    let (answer, hold) = held(taken(&ana_json_with_avatar(NEW_AVATAR)));
    let api = server().await;
    serve(&api, get(PROFILE), taken(&ana_json())).await;
    serve(&api, patch(AVATAR), answer).await;
    let rig = Rig::on(api, Some(ANA_TOKEN));
    assert!(shows(&rig.account, &signed_in(ANA, Some(ana()))).await);
    (Arc::new(rig), hold)
}

async fn upload_of(rig: Arc<Rig>, file: PathBuf) -> Result<Profile, UploadError> {
    rig.account.upload(ImageKind::Avatar, &file).await
}

/// What an upload answers when the user signs out while the server holds its answer back,
/// whether the guest shows, and the avatar of the cached rows.
async fn a_sign_out_during_an_upload() -> (Option<UploadError>, bool, Vec<Option<String>>) {
    let (rig, hold) = with_held_uploads().await;
    let file = picked("avatar.png", PNG);
    let flight = tokio::spawn(upload_of(Arc::clone(&rig), file.path.clone()));
    let (hold, waiting) = hold.arrived().await;
    drop(rig.session.detach());
    hold.open();
    let late = flight.await.expect("joined").err();
    let guest = shows(&rig.account, &ProfileState::Guest).await;
    let avatars = rig.rows().into_iter().map(|(_, avatar)| avatar).collect();
    (late, waiting && guest, avatars)
}

#[test]
fn an_upload_that_ends_after_a_sign_out_is_neither_shown_nor_cached() {
    let seen = block_on(a_sign_out_during_an_upload()).expect("runtime");
    // The sign-out deleted the old row, and the late answer was not written back.
    assert_eq!(seen, (Some(UploadError::SignedOut), true, vec![]));
}

#[test]
fn an_upload_has_sixty_seconds_to_send_and_thirty_to_receive() {
    assert_eq!(
        (
            gatuno_account::UPLOAD_SEND_TIMEOUT,
            gatuno_account::UPLOAD_RECEIVE_TIMEOUT
        ),
        (Duration::from_secs(60), Duration::from_secs(30))
    );
}
