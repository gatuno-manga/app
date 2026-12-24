//! The bootstrap file, the probe and first set-up (#402): the real `gatuno-http` over the
//! `HttpMock` of the testkit and a temporary directory.

#![cfg(test)]

use std::error::Error;
use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::thread;

use gatuno_app::bootstrap::{
    ApiVersion, BootstrapError, BootstrapFile, FirstSetup, FirstSetupError, Keep, Landing,
    MINIMUM_API, MarkerLanding, ProbeError, ReadError, ShellCleanup, State, UpdateError, entry,
    probe,
};
use gatuno_app::config::{
    BootstrapDir, Config, CoverDir, DownloadDir, LogDir, PageCacheDir, SettingsFile, StoreDir,
    TrashDir,
};
use gatuno_app::sign_out::ClearSessionPending;
use gatuno_core::{DeviceId, ServerAddress, ServerOrigin};
use gatuno_device::{
    AppState, CanAuthenticate, ElapsedRealtime, Lifecycle, NetworkKind, StartValues,
};
use gatuno_http::{Config as HttpConfig, Http};
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{
    FakeBiometricPrompt, FakeSecretStore, HttpMock, HttpsListener, ReceivedRequest, RefusedPort,
    ScriptedResponse, TestCa, block_on, signed_in_session,
};
use tempfile::tempdir;

const CANDIDATE: &str = "123e4567-e89b-12d3-a456-426614174000";
const OTHER_ID: &str = "223e4567-e89b-12d3-a456-426614174000";
const LIVENESS: &str = "/health/liveness";
const FIXTURE: &str = include_str!("fixtures/bootstrap_v1.json");

type Outcome = Result<(), Box<dyn Error>>;

fn candidate() -> Result<DeviceId, Box<dyn Error>> {
    Ok(DeviceId::new(CANDIDATE)?)
}

fn file_in(dir: &Path) -> Result<BootstrapFile, Box<dyn Error>> {
    Ok(BootstrapFile::at(&BootstrapDir::new(dir), candidate()?))
}

fn device_start() -> StartValues {
    StartValues {
        lifecycle: Lifecycle {
            state: AppState::Background,
            elapsed: ElapsedRealtime::from_millis(0),
        },
        network: NetworkKind::None,
        can_authenticate: CanAuthenticate::Nothing,
    }
}

/// A config record whose bootstrap directory is `dir`.
fn config_in(dir: &Path) -> Config {
    let other = |name: &str| dir.join(name);
    Config {
        bootstrap_dir: BootstrapDir::new(dir),
        settings_file: SettingsFile::new(other("settings.json")),
        store_dir: StoreDir::new(other("store")),
        cover_dir: CoverDir::new(other("covers")),
        page_cache_dir: PageCacheDir::new(other("pages")),
        download_dir: DownloadDir::new(other("downloads")),
        log_dir: LogDir::new(other("logs")),
        store_trash: TrashDir::new(other("store.trash")),
        cover_trash: TrashDir::new(other("covers.trash")),
        page_cache_trash: TrashDir::new(other("pages.trash")),
        download_trash: TrashDir::new(other("downloads.trash")),
        log_trash: TrashDir::new(other("logs.trash")),
        device_id_candidate: DeviceId::new(CANDIDATE).expect("candidate"),
        secret_store: Arc::new(FakeSecretStore::new()),
        biometric_prompt: Arc::new(FakeBiometricPrompt::new()),
        device_start: device_start(),
    }
}

fn file_path(dir: &Path) -> std::path::PathBuf {
    dir.join("bootstrap.json")
}

fn read_json(dir: &Path) -> Result<serde_json::Value, Box<dyn Error>> {
    Ok(serde_json::from_slice(&std::fs::read(file_path(dir))?)?)
}

/// A client with no server, over real sockets.
fn client_without_server(mock: &HttpMock) -> Result<Arc<Http>, Box<dyn Error>> {
    let origin = ServerOrigin::new(&mock.uri())?;
    let session = signed_in_session(&origin)?;
    Ok(Arc::new(Http::build(HttpConfig::new(
        session, None, CANDIDATE,
    ))?))
}

fn liveness(body: &str) -> Mock {
    Mock::given(method("GET"))
        .and(path(LIVENESS))
        .respond_with(ResponseTemplate::new(200).set_body_raw(body, "application/json"))
}

fn liveness_status(status: u16) -> Mock {
    Mock::given(method("GET"))
        .and(path(LIVENESS))
        .respond_with(ResponseTemplate::new(status))
}

/// The requests the mock got apart from the client's background liveness probe, which reaches the
/// route of the mock on its own schedule and so makes a raw count a race (#743, #748).
async fn seen(mock: &HttpMock) -> usize {
    mock.requests_without_probe().await.len()
}

const FLOOR: ApiVersion = ApiVersion::new(1, 5, 0);

// ---- helpers ----

fn run<T>(scenario: impl Future<Output = Result<T, Box<dyn Error>>>) -> Result<T, Box<dyn Error>> {
    block_on(scenario)?
}

fn write(dir: &Path, text: impl AsRef<[u8]>) -> Outcome {
    Ok(std::fs::write(file_path(dir), text)?)
}

fn written(dir: &Path) -> Result<String, Box<dyn Error>> {
    Ok(std::fs::read_to_string(file_path(dir))?)
}

/// A mock with `answer` as its liveness, probed at its own URL plus `suffix`.
async fn probed(
    answer: Mock,
    suffix: &str,
    minimum: ApiVersion,
) -> Result<Result<ServerAddress, ProbeError>, Box<dyn Error>> {
    let mock = HttpMock::start_without_health().await;
    answer.mount(mock.server()).await;
    let client = client_without_server(&mock)?;
    let result = probe(&client, &format!("{}{suffix}", mock.uri()), minimum).await;
    Ok(result)
}

fn probe_of(answer: Mock) -> Result<ProbeError, Box<dyn Error>> {
    let result = run(probed(answer, "", FLOOR))?;
    Ok(result.err().ok_or("the probe passed")?)
}

/// Nothing is asserted here: a rejected URL is returned with the requests the mock saw.
async fn rejected(url: &str) -> Result<(Option<ProbeError>, usize), Box<dyn Error>> {
    let mock = HttpMock::start_without_health().await;
    let client = client_without_server(&mock)?;
    let error = probe(&client, url, FLOOR).await.err();
    Ok((error, seen(&mock).await))
}

/// A first set-up on a mock whose liveness answers `version`.
struct Scene {
    mock: HttpMock,
    client: Arc<Http>,
    setup: FirstSetup,
}

async fn scene(dir: &Path, version: &str) -> Result<Scene, Box<dyn Error>> {
    let mock = HttpMock::start_without_health().await;
    liveness(&format!(r#"{{"version":"{version}"}}"#))
        .mount(mock.server())
        .await;
    let client = client_without_server(&mock)?;
    let setup = FirstSetup::new(file_in(dir)?, Arc::clone(&client));
    Ok(Scene {
        mock,
        client,
        setup,
    })
}

// ---- the file ----

#[test]
fn a_missing_file_is_a_first_start_that_writes_nothing() {
    let dir = tempdir().expect("dir");
    let state = file_in(dir.path()).expect("file").read().expect("read");

    assert_eq!(state.server, None);
    assert_eq!(state.marker, None);
    assert_eq!(state.landing, Landing::None);
    assert_eq!(state.shell_cleanup, ShellCleanup::None);
    assert_eq!(state.clear_session, ClearSessionPending::None);
    assert_eq!(state.device_id().as_str(), CANDIDATE);
    assert!(!file_path(dir.path()).exists());
}

#[test]
fn the_version_1_fixture_is_read_by_the_current_code() {
    let dir = tempdir().expect("dir");
    write(dir.path(), FIXTURE).expect("write");
    let state = file_in(dir.path()).expect("file").read().expect("read");

    assert_eq!(
        state.server.as_ref().map(ToString::to_string),
        Some("https://gatuno.example/api".to_owned())
    );
    assert_eq!(state.device_id().as_str(), CANDIDATE);
    let marker = state.marker.as_ref().expect("marker");
    assert_eq!(marker.server.to_string(), "https://other.example");
    assert_eq!(marker.landing, MarkerLanding::Home);
    assert_eq!(state.landing, Landing::SignIn);
    assert_eq!(state.shell_cleanup, ShellCleanup::Pending);
    assert_eq!(state.clear_session, ClearSessionPending::Pending);
}

#[test]
fn a_missing_known_field_reads_as_its_default() {
    let dir = tempdir().expect("dir");
    write(dir.path(), r#"{"version":1}"#).expect("write");
    let state = file_in(dir.path()).expect("file").read().expect("read");

    assert_eq!(state.server, None);
    assert_eq!(state.landing, Landing::None);
    assert_eq!(state.clear_session, ClearSessionPending::None);
    assert_eq!(state.device_id().as_str(), CANDIDATE);
}

/// What reading and rewriting an unreadable file did, and the bytes after.
fn unreadable(bytes: &[u8]) -> Result<(ReadError, UpdateError, Vec<u8>), Box<dyn Error>> {
    let dir = tempdir()?;
    write(dir.path(), bytes)?;
    let file = file_in(dir.path())?;
    let read = file.read().err().ok_or("read")?;
    let update = file.set_clear_session_pending().err().ok_or("update")?;
    Ok((read, update, std::fs::read(file_path(dir.path()))?))
}

#[test]
fn an_unreadable_file_fails_and_is_left_untouched() {
    let cases: [&[u8]; 5] = [
        b"{not json",
        b"",
        b"[1]",
        br#"{"version":"1"}"#,
        br#"{"version":1,"server":"nope"}"#,
    ];
    let outcomes: Vec<_> = cases
        .iter()
        .map(|bytes| unreadable(bytes).expect("scenario"))
        .collect();

    for ((read, update, after), bytes) in outcomes.iter().zip(cases) {
        assert_eq!(*read, ReadError::Unreadable);
        assert_eq!(*update, UpdateError::Unreadable(ReadError::Unreadable));
        assert_eq!(after, bytes);
    }
}

#[test]
fn a_file_that_cannot_be_opened_is_unreadable_and_not_replaced() {
    let dir = tempdir().expect("dir");
    std::fs::create_dir(file_path(dir.path())).expect("directory");
    let file = file_in(dir.path()).expect("file");

    assert!(file.read().is_err());
    assert!(file.acknowledge().is_err());
    assert!(file_path(dir.path()).is_dir());
}

#[test]
fn a_newer_version_fails_and_is_left_untouched() {
    let dir = tempdir().expect("dir");
    let text = r#"{"version":2,"server":"https://h","extra":true}"#;
    write(dir.path(), text).expect("write");
    let file = file_in(dir.path()).expect("file");

    assert_eq!(file.read().err(), Some(ReadError::Newer));
    assert_eq!(
        file.reset_clear_session_pending(),
        Err(UpdateError::Unreadable(ReadError::Newer))
    );
    assert_eq!(written(dir.path()).expect("read"), text);
}

fn rewrite_all(dir: &Path) -> Result<serde_json::Value, Box<dyn Error>> {
    write(dir, r#"{"version":1,"theme":{"dark":[1,2]},"note":"kept"}"#)?;
    let file = file_in(dir)?;
    file.set_clear_session_pending()?;
    file.acknowledge()?;
    file.reset_clear_session_pending()?;
    read_json(dir)
}

#[test]
fn a_field_the_app_does_not_know_survives_every_rewrite() {
    let dir = tempdir().expect("dir");
    let json = rewrite_all(dir.path()).expect("rewrites");

    assert_eq!(json["theme"], serde_json::json!({"dark": [1, 2]}));
    assert_eq!(json["note"], "kept");
    assert_eq!(json["version"], 1);
}

#[test]
fn the_file_has_no_boolean_field() {
    let dir = tempdir().expect("dir");
    write(dir.path(), FIXTURE).expect("write");
    file_in(dir.path())
        .expect("file")
        .acknowledge()
        .expect("ack");
    let json = read_json(dir.path()).expect("json");

    let object = json.as_object().expect("object");
    assert!(object.values().all(|value| !value.is_boolean()));
}

fn change_landing(state: &mut State) -> Keep<()> {
    state.landing = Landing::Home;
    Keep::Changed(())
}

fn change_server(state: &mut State) -> Keep<()> {
    state.server = ServerAddress::new("https://h/api").ok();
    Keep::Changed(())
}

/// Every kind of rewrite, through a handle whose candidate is another id.
fn rewrites_with_another_candidate(dir: &Path) -> Result<(), Box<dyn Error>> {
    file_in(dir)?.set_clear_session_pending()?;
    let later = BootstrapFile::at(&BootstrapDir::new(dir), DeviceId::new(OTHER_ID)?);
    later.update(change_server)?;
    later.acknowledge()?;
    later.reset_clear_session_pending()?;
    later.update(change_landing)?;
    Ok(())
}

#[test]
fn the_device_id_is_written_once_and_survives_every_rewrite() {
    let dir = tempdir().expect("dir");
    rewrites_with_another_candidate(dir.path()).expect("rewrites");

    let state = file_in(dir.path()).expect("file").read().expect("read");
    assert_eq!(state.device_id().as_str(), CANDIDATE);
    assert_eq!(read_json(dir.path()).expect("json")["device_id"], CANDIDATE);
}

#[test]
fn the_pending_calls_change_only_their_field() {
    let dir = tempdir().expect("dir");
    write(dir.path(), FIXTURE).expect("write");
    let file = file_in(dir.path()).expect("file");
    let before = file.read().expect("read");

    file.reset_clear_session_pending().expect("reset");
    let reset = file.read().expect("read");
    let mut expected = before.clone();
    expected.clear_session = ClearSessionPending::None;
    assert_eq!(reset, expected);

    file.set_clear_session_pending().expect("set");
    assert_eq!(file.read().expect("read"), before);
}

#[test]
fn the_acknowledge_clears_the_landing_and_the_clean_up_and_nothing_else() {
    let dir = tempdir().expect("dir");
    write(dir.path(), FIXTURE).expect("write");
    let file = file_in(dir.path()).expect("file");
    let before = file.read().expect("read");

    file.acknowledge().expect("ack");
    let after = file.read().expect("read");

    let mut expected = before.clone();
    expected.landing = Landing::None;
    expected.shell_cleanup = ShellCleanup::None;
    assert_eq!(before.landing, Landing::SignIn);
    assert_eq!(after, expected);
}

#[test]
fn a_failed_write_leaves_the_old_file_and_no_temporary_one() {
    let dir = tempdir().expect("dir");
    write(dir.path(), FIXTURE).expect("write");
    // A directory in the place of the temporary file makes the write fail before the rename.
    std::fs::create_dir(dir.path().join("bootstrap.json.tmp")).expect("directory");
    let file = file_in(dir.path()).expect("file");

    assert_eq!(file.acknowledge(), Err(UpdateError::CouldNotSave));
    assert_eq!(written(dir.path()).expect("read"), FIXTURE);
    assert_eq!(file.read().expect("read").landing, Landing::SignIn);
}

#[test]
fn a_failed_first_write_leaves_no_file() {
    let dir = tempdir().expect("dir");
    std::fs::create_dir(dir.path().join("bootstrap.json.tmp")).expect("directory");

    assert_eq!(
        file_in(dir.path())
            .expect("file")
            .set_clear_session_pending(),
        Err(UpdateError::CouldNotSave)
    );
    assert!(!file_path(dir.path()).exists());
}

/// The set and the acknowledge started at once on a file whose "clear session pending" is none.
fn raced(dir: &Path) -> Result<State, Box<dyn Error>> {
    write(
        dir,
        FIXTURE.replace("\"clear_session\": \"pending\"", "\"clear_session\": null"),
    )?;
    let (one, two) = (file_in(dir)?, file_in(dir)?);
    let setter = thread::spawn(move || one.set_clear_session_pending());
    let acknowledger = thread::spawn(move || two.acknowledge());
    setter.join().map_err(|_| "setter")??;
    acknowledger.join().map_err(|_| "acknowledger")??;
    Ok(file_in(dir)?.read()?)
}

#[test]
fn two_rewrites_of_different_fields_started_at_once_both_hold() {
    // Many rounds, since a lost update shows only when the two interleave.
    let rounds: Vec<State> = (0..40)
        .map(|_| raced(tempdir().expect("dir").path()).expect("race"))
        .collect();

    let lost = rounds
        .iter()
        .filter(|state| {
            state.clear_session != ClearSessionPending::Pending
                || state.landing != Landing::None
                || state.shell_cleanup != ShellCleanup::None
                || state.server.is_none()
        })
        .count();
    assert_eq!(lost, 0);
}

#[test]
fn the_entry_reads_the_file_and_the_acknowledge_changes_the_file_only() {
    let dir = tempdir().expect("dir");
    write(dir.path(), FIXTURE).expect("write");
    let config = config_in(dir.path());
    let started = entry(&config).expect("entry");

    file_in(dir.path())
        .expect("file")
        .acknowledge()
        .expect("ack");
    let later = entry(&config).expect("entry");

    assert_eq!(started.landing, Landing::SignIn);
    assert_eq!(started.clear_session, ClearSessionPending::Pending);
    assert_eq!(started.device_id.as_str(), CANDIDATE);
    assert_eq!(
        started.server.as_ref().map(ToString::to_string),
        Some("https://gatuno.example/api".to_owned())
    );
    // The value returned at start is a plain value: the file moved, it did not.
    assert_eq!(started.landing, Landing::SignIn);
    assert_eq!(later.landing, Landing::None);
    assert_eq!(later.server, started.server);
}

#[test]
fn the_entry_of_a_missing_file_is_a_first_start_and_of_a_bad_one_a_typed_error() {
    let dir = tempdir().expect("dir");
    let config = config_in(dir.path());
    let first = entry(&config).expect("entry");
    assert_eq!(first.server, None);
    assert_eq!(first.device_id.as_str(), CANDIDATE);
    assert_eq!(first.clear_session, ClearSessionPending::None);
    assert_eq!(first.landing, Landing::None);
    assert!(!file_path(dir.path()).exists());

    write(dir.path(), "{").expect("write");
    assert_eq!(entry(&config).err(), Some(BootstrapError::Unreadable));
    write(dir.path(), r#"{"version":9}"#).expect("write");
    assert_eq!(entry(&config).err(), Some(BootstrapError::Newer));
}

// ---- the version ----

#[test]
fn versions_parse_and_order() {
    let cases = [
        ("1.18.1", Some(ApiVersion::new(1, 18, 1))),
        ("v2.0.10", Some(ApiVersion::new(2, 0, 10))),
        ("1.2.3-rc.1", Some(ApiVersion::new(1, 2, 3))),
        ("1.2.3+sha", Some(ApiVersion::new(1, 2, 3))),
        ("1.2", None),
        ("1.2.3.4", None),
        ("a.b.c", None),
        ("1..3", None),
        ("", None),
        ("-1.2.3", None),
    ];
    let wrong: Vec<_> = cases
        .iter()
        .filter(|(text, expected)| ApiVersion::parse(text) != *expected)
        .collect();

    assert!(wrong.is_empty(), "{wrong:?}");
    assert!(ApiVersion::new(1, 10, 0) > ApiVersion::new(1, 9, 9));
    assert!(ApiVersion::new(2, 0, 0) > ApiVersion::new(1, 99, 99));
    assert_eq!(ApiVersion::new(1, 2, 3).to_string(), "1.2.3");
}

#[test]
fn the_provisional_minimum_is_not_above_the_newest_release() {
    assert!(MINIMUM_API <= ApiVersion::new(1, 18, 1));
}

// ---- the probe ----

#[test]
fn an_invalid_url_fails_before_any_request_is_sent() {
    let cases = [
        "",
        "   ",
        "localhost:3000",
        "ftp://host",
        "http://",
        "http://h/a?b=c",
        "http://h//x",
    ];
    let outcomes: Vec<_> = cases
        .iter()
        .map(|url| run(rejected(url)).expect("scenario"))
        .collect();

    let wrong = outcomes
        .iter()
        .filter(|outcome| **outcome != (Some(ProbeError::InvalidUrl), 0))
        .count();
    assert_eq!(wrong, 0, "{outcomes:?}");
}

fn passing(
    version: &str,
    suffix: &str,
) -> Result<Result<ServerAddress, ProbeError>, Box<dyn Error>> {
    run(probed(
        liveness(&format!(r#"{{"status":"ok","version":"{version}"}}"#)),
        suffix,
        FLOOR,
    ))
}

#[test]
fn a_probe_passes_on_a_200_at_or_above_the_minimum() {
    let versions = ["1.5.0", "1.5.1", "1.6.0", "2.0.0", "v1.9.0", "1.5.0-rc.2"];
    let results: Vec<_> = versions
        .iter()
        .map(|version| passing(version, "").expect("scenario"))
        .collect();

    assert!(results.iter().all(Result::is_ok), "{results:?}");
}

#[test]
fn a_trailing_slash_is_removed_before_the_probe_and_the_save() {
    let address = passing("1.9.0", "/").expect("scenario").expect("passes");

    assert!(!address.to_string().ends_with('/'));
    assert_eq!(address.base_path(), "");
}

#[test]
fn a_probe_asks_the_liveness_endpoint_under_the_base_path() {
    let answer = Mock::given(method("GET"))
        .and(path("/api/health/liveness"))
        .respond_with(
            ResponseTemplate::new(200).set_body_raw(r#"{"version":"1.9.0"}"#, "application/json"),
        )
        .expect(1);
    let address = run(probed(answer, "/api/", FLOOR))
        .expect("scenario")
        .expect("passes");

    assert_eq!(address.base_path(), "/api");
}

#[test]
fn a_probe_below_the_minimum_fails_as_too_old() {
    let versions = ["1.4.9", "0.9.0", "1.0.0"];
    let results: Vec<_> = versions
        .iter()
        .map(|version| {
            run(probed(
                liveness(&format!(r#"{{"version":"{version}"}}"#)),
                "",
                FLOOR,
            ))
            .expect("scenario")
            .err()
        })
        .collect();

    assert!(
        results
            .iter()
            .all(|error| *error == Some(ProbeError::ServerTooOld)),
        "{results:?}"
    );
}

#[test]
fn a_minimum_the_caller_passes_is_the_one_applied() {
    let against = |minimum| {
        run(probed(liveness(r#"{"version":"1.2.3"}"#), "", minimum))
            .expect("scenario")
            .err()
    };

    assert_eq!(against(ApiVersion::new(1, 2, 3)), None);
    assert_eq!(against(ApiVersion::new(1, 2, 2)), None);
    assert_eq!(
        against(ApiVersion::new(1, 2, 4)),
        Some(ProbeError::ServerTooOld)
    );
    assert_eq!(
        against(ApiVersion::new(2, 0, 0)),
        Some(ProbeError::ServerTooOld)
    );
}

#[test]
fn an_object_without_a_readable_version_predates_the_field_and_is_too_old() {
    let bodies = [
        r#"{"status":"ok"}"#,
        r#"{"version":7}"#,
        r#"{"version":"x"}"#,
    ];
    let results: Vec<_> = bodies
        .iter()
        .map(|body| probe_of(liveness(body)).expect("scenario"))
        .collect();

    assert!(
        results
            .iter()
            .all(|error| *error == ProbeError::ServerTooOld),
        "{results:?}"
    );
}

#[test]
fn an_answer_that_is_not_the_liveness_of_a_gatuno_server_is_refused() {
    let cases: Vec<(&str, Mock, ProbeError)> = vec![
        ("a 404", liveness_status(404), ProbeError::NotGatunoServer),
        ("a 500", liveness_status(500), ProbeError::NotGatunoServer),
        ("a 401", liveness_status(401), ProbeError::NotGatunoServer),
        ("a 204", liveness_status(204), ProbeError::NotGatunoServer),
        ("a 502", liveness_status(502), ProbeError::Unreachable),
        ("a 503", liveness_status(503), ProbeError::Unreachable),
        ("a 504", liveness_status(504), ProbeError::Unreachable),
        ("text", liveness("hello"), ProbeError::NotGatunoServer),
        ("a list", liveness("[]"), ProbeError::NotGatunoServer),
        ("no body", liveness(""), ProbeError::NotGatunoServer),
    ];
    let wrong: Vec<_> = cases
        .into_iter()
        .filter_map(|(name, answer, expected)| {
            let got = probe_of(answer).expect("scenario");
            (got != expected).then_some((name, got))
        })
        .collect();

    assert!(wrong.is_empty(), "{wrong:?}");
}

fn redirect_to(target: &str) -> Mock {
    Mock::given(method("GET"))
        .and(path(LIVENESS))
        .respond_with(ResponseTemplate::new(302).insert_header("location", target))
}

#[test]
fn a_redirect_to_https_of_the_same_host_names_the_port_and_is_not_followed() {
    let got = probe_of(redirect_to("https://127.0.0.1:8443/health/liveness")).expect("scenario");
    assert_eq!(got, ProbeError::RedirectedToHttps { port: Some(8443) });
    let default_port =
        probe_of(redirect_to("https://127.0.0.1/health/liveness")).expect("scenario");
    assert_eq!(default_port, ProbeError::RedirectedToHttps { port: None });
}

#[test]
fn a_redirect_to_another_host_is_redirected_without_an_address() {
    let got = probe_of(redirect_to("https://elsewhere.example/health/liveness")).expect("scenario");
    assert_eq!(got, ProbeError::Redirected);
}

async fn probe_refused() -> Result<Option<ProbeError>, Box<dyn Error>> {
    let mock = HttpMock::start_without_health().await;
    let client = client_without_server(&mock)?;
    let refused = RefusedPort::bind()?;
    Ok(probe(&client, &refused.uri(), FLOOR).await.err())
}

#[test]
fn a_server_that_refuses_the_connection_is_unreachable() {
    assert_eq!(
        run(probe_refused()).expect("scenario"),
        Some(ProbeError::Unreachable)
    );
}

fn untrusted_answer(_: &ReceivedRequest) -> ScriptedResponse {
    ScriptedResponse::new(200, r#"{"version":"9.9.9"}"#)
}

async fn probe_untrusted() -> Result<Option<ProbeError>, Box<dyn Error>> {
    let mock = HttpMock::start_without_health().await;
    let client = client_without_server(&mock)?;
    let authority = TestCa::generate()?;
    let server = HttpsListener::start(&authority, "localhost", untrusted_answer).await?;
    Ok(probe(&client, &server.uri(), FLOOR).await.err())
}

#[test]
fn a_certificate_the_platform_does_not_trust_is_a_tls_failure() {
    assert_eq!(
        run(probe_untrusted()).expect("scenario"),
        Some(ProbeError::Tls)
    );
}

/// The headers of the one request the probe sent, and the base URL of the client afterwards.
async fn headers_of_probe() -> Result<(Vec<String>, Option<ServerAddress>), Box<dyn Error>> {
    let mock = HttpMock::start_without_health().await;
    // Under a path of its own, so the client's background probe of the root cannot be mistaken for
    // the one under test (#743).
    Mock::given(method("GET"))
        .and(path("/own/health/liveness"))
        .respond_with(
            ResponseTemplate::new(200).set_body_raw(r#"{"version":"1.9.0"}"#, "application/json"),
        )
        .mount(mock.server())
        .await;
    let client = client_without_server(&mock)?;
    probe(&client, &format!("{}/own", mock.uri()), FLOOR)
        .await
        .map_err(|error| error.to_string())?;
    let requests = mock.requests_to("/own/health/liveness").await;
    let [only] = requests.as_slice() else {
        return Err("one request".into());
    };
    let names = only.headers.keys().map(ToString::to_string).collect();
    Ok((names, client.base_url().cloned()))
}

#[test]
fn a_probe_carries_no_credentials_and_leaves_the_client_without_a_server() {
    let (names, base) = run(headers_of_probe()).expect("scenario");

    let credentials: Vec<_> = names
        .iter()
        .filter(|name| ["authorization", "cookie", "x-device-id"].contains(&name.as_str()))
        .collect();
    assert!(credentials.is_empty(), "{credentials:?}");
    assert_eq!(base, None);
}

// ---- first set-up ----

async fn set_up_once(dir: &Path) -> Result<(String, Option<String>, State, u16), Box<dyn Error>> {
    let scene = scene(dir, "1.18.1").await?;
    scene
        .setup
        .run(&format!("{}/", scene.mock.uri()))
        .await
        .map_err(|error| error.to_string())?;
    let state = file_in(dir)?.read()?;
    let reply = scene.client.get("/health/liveness").send().await?;
    Ok((
        scene.mock.uri(),
        scene.client.base_url().map(ToString::to_string),
        state,
        reply.status().as_u16(),
    ))
}

#[test]
fn first_set_up_saves_the_url_and_leaves_the_no_server_state_with_no_restart() {
    let dir = tempdir().expect("dir");
    let (uri, base, state, status) = run(set_up_once(dir.path())).expect("scenario");

    assert_eq!(base, Some(uri.clone()));
    assert_eq!(state.server.as_ref().map(ToString::to_string), Some(uri));
    assert_eq!(state.marker, None);
    assert_eq!(state.device_id().as_str(), CANDIDATE);
    // The client reaches the server by path, in the same process.
    assert_eq!(status, 200);
}

const OTHER_LIVENESS: &str = "/other/health/liveness";

async fn set_up_twice(
    dir: &Path,
) -> Result<(Result<(), FirstSetupError>, Vec<u8>, Vec<u8>, usize, usize), Box<dyn Error>> {
    let scene = scene(dir, "1.18.1").await?;
    scene
        .setup
        .run(&scene.mock.uri())
        .await
        .map_err(|error| error.to_string())?;
    let before = std::fs::read(file_path(dir))?;
    // The second address has a path of its own: a probe of it would be the only request there,
    // whatever the background probe of the client does at the root (#743).
    let again = scene
        .setup
        .run(&format!("{}/other", scene.mock.uri()))
        .await;
    Ok((
        again,
        before,
        std::fs::read(file_path(dir))?,
        0,
        scene.mock.request_count(OTHER_LIVENESS).await,
    ))
}

#[test]
fn a_second_first_set_up_fails_and_changes_nothing() {
    let dir = tempdir().expect("dir");
    let (again, before, after, requests_before, requests_after) =
        run(set_up_twice(dir.path())).expect("scenario");

    assert_eq!(again, Err(FirstSetupError::AlreadySet));
    assert_eq!(before, after);
    assert_eq!(
        requests_before, requests_after,
        "a probe of the second address"
    );
}

async fn set_up_over_saved(
    dir: &Path,
) -> Result<(Result<(), FirstSetupError>, Option<ServerAddress>, usize), Box<dyn Error>> {
    let scene = scene(dir, "1.18.1").await?;
    let result = scene
        .setup
        .run(&format!("{}/other", scene.mock.uri()))
        .await;
    Ok((
        result,
        scene.client.base_url().cloned(),
        scene.mock.request_count(OTHER_LIVENESS).await,
    ))
}

#[test]
fn a_saved_url_blocks_first_set_up_even_for_a_fresh_client() {
    let dir = tempdir().expect("dir");
    write(dir.path(), FIXTURE).expect("write");
    let (result, base, requests) = run(set_up_over_saved(dir.path())).expect("scenario");

    assert_eq!(result, Err(FirstSetupError::AlreadySet));
    assert_eq!(base, None);
    assert_eq!(requests, 0);
}

async fn failed_set_ups(
    dir: &Path,
) -> Result<(Vec<Result<(), FirstSetupError>>, Option<ServerAddress>), Box<dyn Error>> {
    let scene = scene(dir, "1.0.0").await?;
    let results = vec![
        scene.setup.run("").await,
        scene.setup.run_with(&scene.mock.uri(), FLOOR).await,
        scene.setup.run(&RefusedPort::bind()?.uri()).await,
    ];
    Ok((results, scene.client.base_url().cloned()))
}

#[test]
fn a_failed_first_set_up_saves_nothing_and_keeps_the_no_server_state() {
    let dir = tempdir().expect("dir");
    let (results, base) = run(failed_set_ups(dir.path())).expect("scenario");

    assert_eq!(
        results,
        [
            Err(FirstSetupError::InvalidUrl),
            Err(FirstSetupError::ServerTooOld),
            Err(FirstSetupError::Unreachable),
        ]
    );
    assert!(!file_path(dir.path()).exists());
    assert_eq!(base, None);
}

#[test]
fn first_set_up_maps_each_probe_failure_to_its_own_error() {
    let pairs = [
        (ProbeError::InvalidUrl, FirstSetupError::InvalidUrl),
        (ProbeError::Unreachable, FirstSetupError::Unreachable),
        (
            ProbeError::NotGatunoServer,
            FirstSetupError::NotGatunoServer,
        ),
        (ProbeError::Tls, FirstSetupError::Tls),
        (ProbeError::Redirected, FirstSetupError::Redirected),
        (
            ProbeError::RedirectedToHttps { port: None },
            FirstSetupError::RedirectedToHttps { port: None },
        ),
        (ProbeError::ServerTooOld, FirstSetupError::ServerTooOld),
    ];
    let wrong = pairs
        .iter()
        .filter(|(probe_error, expected)| FirstSetupError::from(*probe_error) != *expected)
        .count();

    assert_eq!(wrong, 0);
}

async fn set_up_once_more(
    dir: &Path,
) -> Result<(Result<(), FirstSetupError>, Option<ServerAddress>), Box<dyn Error>> {
    let scene = scene(dir, "1.18.1").await?;
    let result = scene.setup.run(&scene.mock.uri()).await;
    Ok((result, scene.client.base_url().cloned()))
}

#[test]
fn first_set_up_that_cannot_write_fails_as_could_not_save_and_changes_nothing() {
    let dir = tempdir().expect("dir");
    std::fs::create_dir(dir.path().join("bootstrap.json.tmp")).expect("directory");
    let (result, base) = run(set_up_once_more(dir.path())).expect("scenario");

    assert_eq!(result, Err(FirstSetupError::CouldNotSave));
    assert_eq!(base, None);
    assert!(!file_path(dir.path()).exists());
}

#[test]
fn first_set_up_never_overwrites_an_unreadable_file() {
    let dir = tempdir().expect("dir");
    write(dir.path(), "{broken").expect("write");
    let (result, base) = run(set_up_once_more(dir.path())).expect("scenario");

    assert_eq!(result, Err(FirstSetupError::CouldNotSave));
    assert_eq!(base, None);
    assert_eq!(written(dir.path()).expect("read"), "{broken");
}

// ---- limits ----

/// A read and a rewrite of the file at `target`, and what is there afterwards.
fn unreadable_at(
    dir: &Path,
    target: &Path,
) -> Result<(ReadError, UpdateError, bool), Box<dyn Error>> {
    std::os::unix::fs::symlink(target, file_path(dir))?;
    let file = file_in(dir)?;
    let read = file.read().err().ok_or("read")?;
    let update = file.acknowledge().err().ok_or("update")?;
    let still_link = std::fs::symlink_metadata(file_path(dir))?
        .file_type()
        .is_symlink();
    Ok((read, update, still_link))
}

#[test]
fn a_file_over_one_mebibyte_is_unreadable_and_never_rewritten() {
    let dir = tempdir().expect("dir");
    let huge = vec![b' '; 2 * 1024 * 1024];
    write(dir.path(), &huge).expect("write");
    let file = file_in(dir.path()).expect("file");

    assert_eq!(file.read().err(), Some(ReadError::Unreadable));
    assert!(file.acknowledge().is_err());
    assert_eq!(std::fs::read(file_path(dir.path())).expect("read"), huge);
}

#[test]
fn a_symlink_to_a_huge_file_or_a_directory_is_unreadable_and_left_alone() {
    let (dir, elsewhere) = (tempdir().expect("dir"), tempdir().expect("dir"));
    let huge = elsewhere.path().join("huge");
    std::fs::write(&huge, vec![b' '; 2 * 1024 * 1024]).expect("huge");
    let (to_file, to_directory) = (tempdir().expect("dir"), tempdir().expect("dir"));

    let file_case = unreadable_at(to_file.path(), &huge).expect("scenario");
    let directory_case = unreadable_at(to_directory.path(), elsewhere.path()).expect("scenario");
    drop(dir);

    for (read, update, still_link) in [file_case, directory_case] {
        assert_eq!(read, ReadError::Unreadable);
        assert_eq!(update, UpdateError::Unreadable(ReadError::Unreadable));
        assert!(still_link);
    }
}

#[test]
fn a_liveness_body_over_the_cap_is_not_a_gatuno_server_and_nothing_hangs() {
    let padding = "x".repeat(100 * 1024);
    let body = format!(r#"{{"version":"9.9.9","pad":"{padding}"}}"#);

    assert_eq!(
        probe_of(liveness(&body)).expect("scenario"),
        ProbeError::NotGatunoServer
    );
}
