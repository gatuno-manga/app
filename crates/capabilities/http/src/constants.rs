//! The constants of the client: timeouts, headers and the endpoints of the API.

use std::time::Duration;

/// How long a connection may take to open (`SYNC-O6`).
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// How long the client waits for the next bytes of a response (`SYNC-O6`).
pub const RECEIVE_TIMEOUT: Duration = Duration::from_secs(3);
/// The most redirects one request follows.
pub const MAX_REDIRECTS: usize = 10;

/// How long the server must keep answering before it is reported reachable again.
pub const STABLE_PERIOD: Duration = Duration::from_secs(2);
/// The delays between probes while the server is unreachable; the last one repeats.
pub const PROBE_BACKOFF: [Duration; 5] = [
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
    Duration::from_secs(16),
    Duration::from_secs(30),
];

/// The waits before a throttled request is sent again when the answer names none, so also how many
/// times it is sent again (#944).
pub const THROTTLE_BACKOFF: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
];
/// The time all the waits of one request may take together, its places in the line included. A
/// wait that would pass it is not made, and the request fails at once.
pub const THROTTLE_BUDGET: Duration = Duration::from_secs(10);
/// The same for a read that has something saved to show instead (#973): long enough for the first
/// repeat, and for the window of one second of the api.
pub const THROTTLE_BUDGET_BRIEF: Duration = Duration::from_millis(1500);
/// The longest wait a failure reports, whatever the answer names.
pub const MAX_NAMED_WAIT: Duration = Duration::from_hours(24);
/// The time between two throttled requests that come back: 3 in a second, the limit of a guest.
pub const THROTTLE_GAP: Duration = Duration::from_millis(350);
/// The places in the line of the throttled requests, so the line adds 3.15 s to a wait at most.
pub const THROTTLE_PLACES: u32 = 10;

/// The `Referer` of every request, as in v0.4.1.
pub const REFERER: &str = "https://gatuno.canto.internal/";
/// The `x-client-platform` header, sent to the server origin.
pub const CLIENT_PLATFORM_HEADER: &str = "x-client-platform";
/// The value of `x-client-platform`.
pub const CLIENT_PLATFORM: &str = "mobile";
/// The per-device id header, sent to the server origin.
pub const DEVICE_ID_HEADER: &str = "x-device-id";

/// The paths of the API, relative to the server address: its origin and base path.
pub mod endpoint {
    /// Health check, the connectivity probe.
    pub const HEALTH_LIVENESS: &str = "/health/liveness";
    /// Sign in.
    pub const SIGN_IN: &str = "/auth/signin";
    /// Sign up.
    pub const SIGN_UP: &str = "/auth/signup";
    /// Token refresh.
    pub const AUTH_REFRESH: &str = "/auth/refresh";
    /// Logout. The api has it as a `GET` only.
    pub const LOGOUT: &str = "/auth/logout";
    /// What the path of every MFA route starts with.
    pub const MFA_PREFIX: &str = "/auth/mfa/";
    /// MFA: verify a login.
    pub const MFA_VERIFY_LOGIN: &str = "/auth/mfa/verify-login";
    /// MFA: status.
    pub const MFA_STATUS: &str = "/auth/mfa/status";
    /// MFA: start TOTP set-up.
    pub const MFA_TOTP_SETUP: &str = "/auth/mfa/totp/setup";
    /// MFA: verify TOTP set-up.
    pub const MFA_TOTP_VERIFY_SETUP: &str = "/auth/mfa/totp/verify-setup";
    /// MFA: disable TOTP.
    pub const MFA_TOTP_DISABLE: &str = "/auth/mfa/totp/disable";
    /// Books.
    pub const BOOKS: &str = "/books";
    /// Tags, a filter lookup.
    pub const TAGS: &str = "/tags";
    /// Authors, a filter lookup.
    pub const AUTHORS: &str = "/authors";
    /// Chapters.
    pub const CHAPTERS: &str = "/chapters";
    /// `POST`: the data of several chapters, by their ids.
    pub const CHAPTERS_BATCH_DATA: &str = "/chapters/batch/data";
    /// Mark many chapters read. Up to v2.7.0 the api answers it with a 404: an earlier route takes
    /// `batch` as the id of a chapter (gatuno-manga/api PR #256).
    pub const CHAPTERS_BATCH_READ: &str = "/chapters/batch/read";
    /// The profile of the signed-in user.
    pub const USERS_ME: &str = "/users/me";
    /// Upload of the avatar of the signed-in user.
    pub const USERS_ME_AVATAR: &str = "/users/me/avatar";
    /// Upload of the banner of the signed-in user.
    pub const USERS_ME_BANNER: &str = "/users/me/banner";
    /// Reading progress.
    pub const READING_PROGRESS: &str = "/users/me/reading-progress";
    /// Reading progress sync.
    pub const READING_PROGRESS_SYNC: &str = "/users/me/reading-progress/sync";
    /// The unified sync route.
    pub const SYNC_UNIFIED: &str = "/sync";
    /// The book requests: creating one.
    pub const BOOK_REQUESTS: &str = "/book-requests";
    /// The book requests of the signed-in user.
    pub const BOOK_REQUESTS_ME: &str = "/book-requests/me";
    /// GraphQL.
    pub const GRAPHQL: &str = "/graphql";
    /// Object storage prefix.
    pub const S3_PREFIX: &str = "/s3/";
}
