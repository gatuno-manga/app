//! The state of the profile page, and the rule that joins it from the user of the session, the
//! profile of `account` and what the screen is doing.

use std::fmt;

use gatuno_account::{ImageKind, Profile, ProfileState, UploadError};
use gatuno_core::UserId;

/// What the page shows of a user whose profile is known. Its `Debug` holds no value, for the
/// name can come from the email.
#[derive(Clone, PartialEq, Eq)]
pub struct Known {
    /// The display name, by the rule of `account` (`USER-C2`).
    pub display_name: String,
    /// The email address; empty when the server sent none.
    pub email: String,
    /// The absolute URL of the avatar.
    pub avatar_url: Option<String>,
    /// The absolute URL of the banner.
    pub banner_url: Option<String>,
}

impl fmt::Debug for Known {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Known").finish_non_exhaustive()
    }
}

impl From<&Profile> for Known {
    fn from(profile: &Profile) -> Self {
        Self {
            display_name: profile.display_name().to_owned(),
            email: profile.email.clone(),
            avatar_url: profile.avatar_url.clone(),
            banner_url: profile.banner_url.clone(),
        }
    }
}

/// Who the page shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Identity {
    /// Nobody is signed in.
    Guest,
    /// A user is signed in, nothing is known of them yet and the first refresh runs: the
    /// skeleton.
    Loading,
    /// A user is signed in, nothing is known of them and the refresh failed, as in a first
    /// start offline: a neutral label. A profile that arrives later replaces it.
    Unnamed,
    /// The last profile known of the user.
    Known(Known),
}

/// Whether the images can be changed (`USER-C13`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Editing {
    /// A user is signed in.
    Available,
    /// Nobody is.
    Unavailable,
}

/// What an image of the page is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UploadStatus {
    /// No upload runs.
    Idle,
    /// A new image is on its way, or waits for the upload of the other one to end; the old one
    /// still shows (`USER-C12`).
    Uploading,
}

/// Why an upload failed (`USER-C11`). A sign-out is not a reason: it is silent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FailureReason {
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

impl FailureReason {
    /// The reason to show for `error`; `None` for a sign-out.
    #[must_use]
    pub const fn of(error: UploadError) -> Option<Self> {
        match error {
            UploadError::UnsupportedType => Some(Self::UnsupportedType),
            UploadError::TooLarge { limit_megabytes } => Some(Self::TooLarge { limit_megabytes }),
            UploadError::Forbidden => Some(Self::Forbidden),
            UploadError::Network => Some(Self::Network),
            UploadError::Unknown => Some(Self::Unknown),
            UploadError::SignedOut => None,
        }
    }
}

/// An upload that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Failure {
    /// Which image.
    pub kind: ImageKind,
    /// Why.
    pub reason: FailureReason,
}

/// How the screen reduces a picked image before it uploads it (`USER-C8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageLimits {
    /// The widest image, in pixels. A narrower one is not enlarged.
    pub max_width: u32,
    /// The JPEG quality, out of 100.
    pub jpeg_quality: u32,
}

impl ImageLimits {
    /// The limits of `kind`.
    #[must_use]
    pub const fn of(kind: ImageKind) -> Self {
        let max_width = match kind {
            ImageKind::Avatar => 1024,
            ImageKind::Banner => 2048,
        };
        Self {
            max_width,
            jpeg_quality: 85,
        }
    }
}

/// Tells one upload of a screen from every other. A later upload has a greater id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UploadId(u64);

impl UploadId {
    /// Wraps the number.
    #[must_use]
    pub const fn new(number: u64) -> Self {
        Self(number)
    }

    /// The number.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }
}

/// Whether the upload command took the file it was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Admission {
    /// The upload started, or waits for the one of the other image. The file is in use until
    /// the last ended upload of its kind in the state is this one or a later one.
    Started(UploadId),
    /// Nothing started and the state is as it was: an upload of the kind runs, nobody is signed
    /// in, or the screen is closed. The file is not used.
    Ignored,
}

/// How far the refresh of the page is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refresh {
    /// The first try has not ended.
    Running,
    /// It has, well or not.
    Ended,
}

/// What the screen is doing for the user it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    /// The refresh.
    pub refresh: Refresh,
    /// The kinds an upload runs for.
    pub uploading: Vec<ImageKind>,
    /// The last upload that failed, until the next one starts.
    pub failure: Option<Failure>,
    /// The last upload of the avatar that ended.
    pub avatar_ended: Option<UploadId>,
    /// The last upload of the banner that ended.
    pub banner_ended: Option<UploadId>,
}

impl Activity {
    fn upload_of(&self, kind: ImageKind) -> UploadStatus {
        let running = self.uploading.iter().find(|each| **each == kind);
        running.map_or(UploadStatus::Idle, |_| UploadStatus::Uploading)
    }
}

/// The state of the profile page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// Who the page shows.
    pub identity: Identity,
    /// Whether the images can be changed.
    pub editing: Editing,
    /// What the avatar is doing.
    pub avatar_upload: UploadStatus,
    /// What the banner is doing.
    pub banner_upload: UploadStatus,
    /// The last upload of the avatar that ended: well, with a failure, or stopped. It tells
    /// two uploads that end alike apart, whichever user they were of.
    pub avatar_ended: Option<UploadId>,
    /// The last upload of the banner that ended.
    pub banner_ended: Option<UploadId>,
    /// The last upload that failed, until the next one of either image starts.
    pub failure: Option<Failure>,
    /// How to reduce a picked avatar.
    pub avatar_limits: ImageLimits,
    /// How to reduce a picked banner.
    pub banner_limits: ImageLimits,
}

impl State {
    /// The state for `user`, the user of the session now. `activity` is that user's too;
    /// `profile` may still be of another one, and then counts as not known.
    #[must_use]
    pub fn of(user: Option<&UserId>, profile: &ProfileState, activity: &Activity) -> Self {
        Self {
            identity: identity_of(user, profile, activity.refresh),
            editing: user.map_or(Editing::Unavailable, |_| Editing::Available),
            avatar_upload: activity.upload_of(ImageKind::Avatar),
            banner_upload: activity.upload_of(ImageKind::Banner),
            avatar_ended: activity.avatar_ended,
            banner_ended: activity.banner_ended,
            failure: activity.failure,
            avatar_limits: ImageLimits::of(ImageKind::Avatar),
            banner_limits: ImageLimits::of(ImageKind::Banner),
        }
    }
}

fn identity_of(user: Option<&UserId>, profile: &ProfileState, refresh: Refresh) -> Identity {
    let known = profile
        .profile()
        .filter(|known| Some(&known.user_id) == user);
    match (user, known, refresh) {
        (None, ..) => Identity::Guest,
        (Some(_), Some(known), _) => Identity::Known(Known::from(known)),
        (Some(_), None, Refresh::Running) => Identity::Loading,
        (Some(_), None, Refresh::Ended) => Identity::Unnamed,
    }
}
