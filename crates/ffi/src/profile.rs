//! `UniFFI` bindings of the `gatuno-profile` crate.
//!
//! The profile page (#416): [`Profile::open`] builds a [`ProfileScreen`], which takes no input,
//! shows what is known at once and refreshes it. The state has a stream; the one command is
//! [`ProfileScreen::upload`]. No message string crosses: a failure is a variant.
//!
//! What the screen reads from the state (the frames of #414):
//!
//! - `identity` is the skeleton while `Loading`, and a neutral label while `Unnamed`: signed in,
//!   nothing cached and the refresh failed, as in a first start offline;
//! - `avatar_upload` and `banner_upload` say which image is dimmed (`USER-C12`);
//! - `failure` is the message under the identity until the next upload starts (`USER-C11`);
//! - `avatar_limits` and `banner_limits` are what a picked image is reduced to before the upload
//!   (`USER-C8`).
//!
//! The rule for the picked file, which is the screen's (#574): delete it when
//! [`ProfileScreen::upload`] answers `Ignored` or fails, and otherwise once `avatar_ended` or
//! `banner_ended`, by its kind, is at least the id that `Started` gave, or after `finish()`; never
//! by the upload status, which a conflated stream can show too early or not at all.
//!
//! The state holds the name and the email. `Debug` here leaves them out; the `toString()` of the
//! generated Kotlin data class does not, so Kotlin never logs a state.

use std::path::PathBuf;
use std::sync::Arc;

use gatuno_account::ImageKind;
use gatuno_core::ErrorCode;
use gatuno_profile::Screen;
use gatuno_profile::domain::{self as model, UploadId};
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::gate::Gate;
use crate::start::{Feature, Over};
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `profile` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Profile {
    inner: gatuno_profile::Profile,
    gate: Gate,
}

impl Feature for Profile {
    /// Over `account`, the session, the client and the runtime its screens work on.
    fn build(gate: Gate, over: &Over<'_>) -> Self {
        let wiring = gatuno_profile::Wiring {
            account: over.domains.account.inner(),
            session: over.capabilities.session.inner(),
            http: over.capabilities.http.inner(),
            runtime: Handle::current(),
        };
        Self {
            inner: gatuno_profile::Profile::build(wiring),
            gate,
        }
    }
}

#[uniffi::export]
impl Profile {
    /// The screen of the profile page. It takes no input and returns at once with what is known
    /// of the user; the caller closes it when the screen leaves the back stack.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open(&self) -> Result<Arc<ProfileScreen>, ErrorCode> {
        self.gate.enter()?;
        Ok(Arc::new(ProfileScreen {
            screen: self.inner.open(),
            gate: self.gate.clone(),
        }))
    }
}

/// The screen object of the profile page. Kotlin gets it from [`Profile::open`].
#[derive(Debug, uniffi::Object)]
pub struct ProfileScreen {
    screen: Screen,
    gate: Gate,
}

#[uniffi::export]
impl ProfileScreen {
    /// The state now, so the screen has one before the first value of the stream arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<ProfileState, ErrorCode> {
        self.gate.enter()?;
        Ok(ProfileState::from(&self.screen.state()))
    }

    /// Tells `listener` the state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn ProfileStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingState {
            state: self.screen.watch(),
        };
        self.gate.subscribe(watched, StateSink(listener))
    }

    /// Uploads the file at `path`, a local file and not a content URI, as the new image `kind`.
    /// It returns at once; the state says how the upload goes. A second upload of a kind that is
    /// uploading is ignored.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command. The file is not used then.
    pub fn upload(
        &self,
        kind: ProfileImageKind,
        path: String,
    ) -> Result<ProfileUploadStart, ErrorCode> {
        self.gate.enter()?;
        Ok(self.screen.upload(kind.into(), PathBuf::from(path)).into())
    }

    /// Ends the refresh, the uploads and the watches of the screen; every later upload is
    /// ignored. Not named `close`: that would collide with `close()` of the generated
    /// `Disposable` in Kotlin.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn finish(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.close();
        Ok(())
    }
}

/// One of the two images of a profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ProfileImageKind {
    /// The avatar.
    Avatar,
    /// The banner.
    Banner,
}

impl From<ProfileImageKind> for ImageKind {
    fn from(kind: ProfileImageKind) -> Self {
        match kind {
            ProfileImageKind::Avatar => Self::Avatar,
            ProfileImageKind::Banner => Self::Banner,
        }
    }
}

impl From<ImageKind> for ProfileImageKind {
    fn from(kind: ImageKind) -> Self {
        match kind {
            ImageKind::Avatar => Self::Avatar,
            ImageKind::Banner => Self::Banner,
        }
    }
}

/// Whether an upload took its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ProfileUploadStart {
    /// The upload started, or waits for the one of the other image.
    Started {
        /// Its id, to compare with the last ended one of its kind in the state.
        upload_id: UploadId,
    },
    /// Nothing started and the file is not used: an upload of the kind runs, nobody is signed
    /// in, or the screen is closed.
    Ignored,
}

impl From<model::Admission> for ProfileUploadStart {
    fn from(admission: model::Admission) -> Self {
        match admission {
            model::Admission::Started(upload_id) => Self::Started { upload_id },
            model::Admission::Ignored => Self::Ignored,
        }
    }
}

/// Who the page shows.
#[derive(Clone, PartialEq, Eq, uniffi::Enum)]
pub enum ProfileIdentity {
    /// Nobody is signed in.
    Guest,
    /// Signed in, with nothing to show yet: the skeleton.
    Loading,
    /// Signed in, with nothing known and a refresh that failed: a neutral label. The refresh is
    /// tried again when the server answers again.
    Unnamed,
    /// The last profile known of the user.
    Known {
        /// The display name (`USER-C2`).
        display_name: String,
        /// The email address; empty when the server sent none.
        email: String,
        /// The absolute URL of the avatar.
        avatar_url: Option<String>,
        /// The absolute URL of the banner.
        banner_url: Option<String>,
    },
}

impl std::fmt::Debug for ProfileIdentity {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Guest => "Guest",
            Self::Loading => "Loading",
            Self::Unnamed => "Unnamed",
            Self::Known { .. } => "Known { .. }",
        })
    }
}

impl From<&model::Identity> for ProfileIdentity {
    fn from(identity: &model::Identity) -> Self {
        match identity {
            model::Identity::Guest => Self::Guest,
            model::Identity::Loading => Self::Loading,
            model::Identity::Unnamed => Self::Unnamed,
            model::Identity::Known(known) => Self::Known {
                display_name: known.display_name.clone(),
                email: known.email.clone(),
                avatar_url: known.avatar_url.clone(),
                banner_url: known.banner_url.clone(),
            },
        }
    }
}

/// Whether the images can be changed (`USER-C13`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ProfileEditing {
    /// A user is signed in.
    Available,
    /// Nobody is: the edit buttons are disabled.
    Unavailable,
}

impl From<model::Editing> for ProfileEditing {
    fn from(editing: model::Editing) -> Self {
        match editing {
            model::Editing::Available => Self::Available,
            model::Editing::Unavailable => Self::Unavailable,
        }
    }
}

/// What an image of the page is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ProfileUploadStatus {
    /// No upload runs.
    Idle,
    /// A new image is on its way, or waits for the other one; the old one still shows.
    Uploading,
}

impl From<model::UploadStatus> for ProfileUploadStatus {
    fn from(status: model::UploadStatus) -> Self {
        match status {
            model::UploadStatus::Idle => Self::Idle,
            model::UploadStatus::Uploading => Self::Uploading,
        }
    }
}

/// Why an upload failed (`USER-C11`). A sign-out during an upload is no failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ProfileUploadReason {
    /// Not a PNG, a JPEG or a WebP image.
    UnsupportedType,
    /// Over the limit of its kind.
    TooLarge {
        /// The limit, in megabytes.
        limit_megabytes: u32,
    },
    /// The server refused the user.
    Forbidden,
    /// The server could not be reached, or the connection broke.
    Network,
    /// Anything else, a file that cannot be read included.
    Unknown,
}

impl From<model::FailureReason> for ProfileUploadReason {
    fn from(reason: model::FailureReason) -> Self {
        use model::FailureReason as Reason;
        match reason {
            Reason::UnsupportedType => Self::UnsupportedType,
            Reason::TooLarge { limit_megabytes } => Self::TooLarge { limit_megabytes },
            Reason::Forbidden => Self::Forbidden,
            Reason::Network => Self::Network,
            Reason::Unknown => Self::Unknown,
        }
    }
}

/// An upload that failed. The old image stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ProfileUploadFailure {
    /// Which image.
    pub kind: ProfileImageKind,
    /// Why.
    pub reason: ProfileUploadReason,
}

impl From<model::Failure> for ProfileUploadFailure {
    fn from(failure: model::Failure) -> Self {
        Self {
            kind: failure.kind.into(),
            reason: failure.reason.into(),
        }
    }
}

/// What a picked image is reduced to before the upload (`USER-C8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ProfileImageLimits {
    /// The widest image, in pixels. A narrower one is not enlarged.
    pub max_width: u32,
    /// The JPEG quality, out of 100.
    pub jpeg_quality: u32,
}

impl From<model::ImageLimits> for ProfileImageLimits {
    fn from(limits: model::ImageLimits) -> Self {
        Self {
            max_width: limits.max_width,
            jpeg_quality: limits.jpeg_quality,
        }
    }
}

/// The state of the profile page.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ProfileState {
    /// Who the page shows.
    pub identity: ProfileIdentity,
    /// Whether the images can be changed.
    pub editing: ProfileEditing,
    /// What the avatar is doing.
    pub avatar_upload: ProfileUploadStatus,
    /// What the banner is doing.
    pub banner_upload: ProfileUploadStatus,
    /// The last upload of the avatar that ended: well, with a failure, or stopped.
    pub avatar_ended: Option<UploadId>,
    /// The last upload of the banner that ended.
    pub banner_ended: Option<UploadId>,
    /// The last upload that failed, until the next one of either image starts.
    pub failure: Option<ProfileUploadFailure>,
    /// What a picked avatar is reduced to.
    pub avatar_limits: ProfileImageLimits,
    /// What a picked banner is reduced to.
    pub banner_limits: ProfileImageLimits,
}

impl From<&model::State> for ProfileState {
    fn from(state: &model::State) -> Self {
        Self {
            identity: ProfileIdentity::from(&state.identity),
            editing: state.editing.into(),
            avatar_upload: state.avatar_upload.into(),
            banner_upload: state.banner_upload.into(),
            avatar_ended: state.avatar_ended,
            banner_ended: state.banner_ended,
            failure: state.failure.map(ProfileUploadFailure::from),
            avatar_limits: state.avatar_limits.into(),
            banner_limits: state.banner_limits.into(),
        }
    }
}

/// Who is told the state of the screen. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait ProfileStateListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: ProfileState) -> Result<(), ListenerFailure>;
    /// The screen is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct StateSink(Arc<dyn ProfileStateListener>);

impl Listener for StateSink {
    type Value = ProfileState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

/// The state as one subscription watches it.
struct WatchingState {
    state: watch::Receiver<model::State>,
}

impl Watched for WatchingState {
    type Value = ProfileState;

    fn current(&self) -> ProfileState {
        ProfileState::from(&*self.state.borrow())
    }

    async fn changed(&mut self) -> Option<ProfileState> {
        self.state.changed().await.ok()?;
        Some(ProfileState::from(&*self.state.borrow_and_update()))
    }
}

#[cfg(test)]
#[path = "profile_tests.rs"]
mod screen_tests;
