//! The shell sends commands on its main thread, so none may wait for the secret store.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use gatuno_authentication::domain::{Activity, MfaSettingsState};
use gatuno_authentication::{Authentication, MfaChallenge, MfaSettings, SignIn};
use gatuno_core::UserId;
use gatuno_http::Config;
use gatuno_session::{Owner, Secret, SecretId, SecretStore, SecretStoreError, Session, TestAuth};
use tokio::sync::Notify;

use crate::common::{
    ADA, Script, built, run, scripted_client, scripted_server, sign_in_input, sign_up_input, tokens,
};

/// A store whose writes wait until the test lets them go, as a slow Keystore.
#[derive(Debug, Default)]
struct SlowStore {
    writing: Notify,
    released: OnceLock<()>,
}

impl SecretStore for SlowStore {
    fn read(&self, _address: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        Ok(None)
    }

    fn write(&self, _address: &SecretId, _value: &Secret) -> Result<(), SecretStoreError> {
        self.writing.notify_one();
        self.released.wait();
        Ok(())
    }

    fn delete(&self, _address: &SecretId) -> Result<(), SecretStoreError> {
        Ok(())
    }

    fn clear_owner(&self, _owner: Owner) -> Result<(), SecretStoreError> {
        Ok(())
    }
}

struct Slow {
    auth: Authentication,
    session: Arc<Session>,
    store: Arc<SlowStore>,
    script: Script,
}

fn slow() -> Slow {
    let store = Arc::new(SlowStore::default());
    let server = scripted_server();
    let secrets: Arc<dyn SecretStore> = Arc::<SlowStore>::clone(&store);
    let session = Session::with_auth_state(secrets, server.origin().clone(), &TestAuth::SignedOut);
    let session = Arc::new(session.expect("session"));
    let config = Config::new(Arc::clone(&session), Some(server), "device-1");
    let (http, script) = scripted_client(config);
    Slow {
        auth: built(&session, Arc::new(http)),
        session,
        store,
        script,
    }
}

/// Every command of the two screens of the second factor.
fn command_mfa(challenge: &MfaChallenge, settings: &MfaSettings) {
    let code = || "123456".to_owned();
    challenge.verify(code());
    let over = challenge.state().outcome;
    assert!(over.is_some(), "no challenge");
    // The tokens are in memory before they are written, so a user is signed in.
    assert_eq!(settings.state(), MfaSettingsState::loading());
    settings.retry();
    settings.begin_setup();
    settings.reconfigure(code());
    settings.confirm_setup(code());
    settings.cancel_setup();
    settings.codes_saved();
    settings.disable(code());
    let shown = (settings.setup_secret(), settings.authenticator_link());
    assert_eq!(shown, (None, None));
    assert!(settings.backup_codes().is_empty());
    settings.close();
    challenge.close();
}

/// Every command a screen has, on new screens and on `busy`, whose answer is being stored.
fn command_all(auth: &Authentication, busy: &SignIn) -> [Activity; 2] {
    let (sign_in, sign_up) = (auth.open_sign_in(), auth.open_sign_up());
    sign_in.submit(sign_in_input());
    sign_up.submit(sign_up_input());
    let (challenge, settings) = (auth.open_mfa_challenge(), auth.open_mfa_settings());
    command_mfa(&challenge, &settings);
    assert_eq!(sign_in.take_notice(), None);
    auth.clear_challenge();
    let seen = [busy.state().activity, sign_in.state().activity];
    busy.close();
    sign_in.close();
    sign_up.close();
    seen
}

#[test]
fn no_command_waits_while_the_tokens_are_being_written() {
    run(async {
        let mut rig = slow();
        let screen = rig.auth.open_sign_in();
        screen.submit(sign_in_input());
        rig.script.next().await.reply(201, &tokens(ADA));
        rig.store.writing.notified().await;

        // The session is locked now. The commands get a thread of their own, so that a wait
        // fails the test and does not hang it.
        let auth = rig.auth;
        let commands = tokio::task::spawn_blocking(move || command_all(&auth, &screen));
        let seen = tokio::time::timeout(Duration::from_secs(5), commands).await;
        rig.store.released.set(()).expect("once");
        let seen = seen
            .expect("no wait for the secret store")
            .expect("no panic");
        assert_eq!(seen, [Activity::Busy; 2]);

        // The answer was being stored before the close, so the sign-in stands.
        let mut saved = rig.session.saved_sign_ins();
        let changed = saved.changed();
        tokio::time::timeout(Duration::from_secs(5), changed)
            .await
            .ok();
        assert_eq!(rig.session.saved_sign_ins().current(), 1);
        let state = rig.session.auth_state().current();
        assert_eq!(state.user_id().map(UserId::as_str), Some(ADA));
    });
}
