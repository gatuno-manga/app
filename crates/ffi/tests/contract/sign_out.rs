//! The sign-out of the app ends the session on the server, also with an access token that has
//! expired (#977).

use std::sync::Arc;
use std::time::Duration;

use gatuno_app::bootstrap::BootstrapFile;
use gatuno_app::config::BootstrapDir;
use gatuno_app::sign_out::{Backing, Ports, SignOut, SignOutResult, Signals};
use gatuno_authentication::domain::SignInOutcome;
use gatuno_content::Covers;
use gatuno_core::DeviceId;
use gatuno_progress::Progress;
use gatuno_realtime::{Config, Realtime};
use gatuno_session::{RefreshOutcome, Token};
use gatuno_testkit::FakeSecretStore;
use tokio::runtime::Handle;

use crate::app::{App, PASSWORD, address, email, run, signed_in};

const DEVICE: &str = "123e4567-e89b-12d3-a456-426614174000";
/// Longer than the access token of this api lives.
const EXPIRY: Duration = Duration::from_secs(21);

fn backing(app: &App) -> Backing {
    let directory = BootstrapDir::new(app.directory.path());
    let candidate = DeviceId::new(DEVICE).expect("device");
    let config = Config::new(Arc::clone(&app.session), Some(address()), DEVICE);
    let (database, session) = (Arc::clone(&app.database), Arc::clone(&app.session));
    Backing {
        session: Arc::clone(&app.session),
        secrets: Arc::new(FakeSecretStore::new()),
        file: BootstrapFile::at(&directory, candidate),
        http: Arc::clone(&app.http),
        realtime: Arc::new(Realtime::build(config).expect("realtime")),
        account: Arc::clone(&app.account),
        content: Arc::clone(&app.content),
        covers: Arc::new(Covers::build(
            Arc::clone(&app.database),
            Arc::clone(&app.images),
        )),
        bootstrap_dir: directory,
        progress: Arc::new(Progress::build(database, session)),
        engine: None,
    }
}

async fn sign_out(app: &App) -> SignOutResult {
    let signals = Signals {
        auth: app.session.auth_state(),
        saved_sign_ins: app.session.saved_sign_ins(),
        session_ended: app.session.session_ended(),
    };
    let flow = SignOut::build(Ports::over(backing(app)), signals, &Handle::current());
    flow.run().await
}

fn refresh_token(app: &App) -> Token {
    let held = app.session.refresh_token_for(address().origin());
    held.expect("signed in")
}

async fn is_dead(app: &App, token: &Token) -> bool {
    let port = app.http.refresh_port();
    let outcome = port.refresh(address().origin(), token).await;
    matches!(outcome, RefreshOutcome::Refused)
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn a_sign_out_ends_the_session_on_the_server_also_with_an_expired_access_token() {
    run(async {
        signed_in().await;
        let app = App::asleep("contract-leaving");
        let signed = app.sign_in((email(), PASSWORD)).await;
        assert_eq!(signed, SignInOutcome::SignedIn);
        let token = refresh_token(&app);
        tokio::time::sleep(EXPIRY).await;
        assert_eq!(sign_out(&app).await, SignOutResult::Cleared);
        assert!(is_dead(&app, &token).await, "the session is still open");
    });
}
