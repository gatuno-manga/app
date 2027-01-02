//! The methods the api has for the paths the app knows, so that a mock can refuse a request with
//! another one (#977).

/// The prefix of every path of the api, which a test server may have or leave out.
const PREFIX: &str = "/api";

/// The routes an app can call in gatuno-manga/api v2.7.0, read from its controllers. A segment
/// that starts with `:` is any one segment. `/graphql` takes a `GET` too, but the app has no use
/// for one.
///
/// The table says which methods a path has, not that the route answers: in v2.7.0
/// `POST /chapters/batch/read` is taken by `POST /chapters/:id/read`, declared before it, and
/// answers 404 (gatuno-manga/api PR #256).
///
/// A route the api gets in a later release is added here when the app calls it.
const ROUTES: [(&str, &[&str]); 46] = [
    ("/health", &["GET"]),
    ("/health/liveness", &["GET"]),
    ("/health/readiness", &["GET"]),
    ("/health/startup", &["GET"]),
    ("/auth/signup", &["POST"]),
    ("/auth/signin", &["POST"]),
    ("/auth/refresh", &["POST"]),
    ("/auth/logout", &["GET"]),
    ("/auth/logout-all", &["GET"]),
    ("/auth/sessions", &["GET"]),
    ("/auth/sessions/:id", &["DELETE"]),
    ("/auth/mfa/status", &["GET"]),
    ("/auth/mfa/verify-login", &["POST"]),
    ("/auth/mfa/totp/setup", &["POST"]),
    ("/auth/mfa/totp/verify-setup", &["POST"]),
    ("/auth/mfa/totp/disable", &["POST"]),
    ("/users", &["PATCH"]),
    ("/users/me", &["GET"]),
    ("/users/me/avatar", &["PATCH"]),
    ("/users/me/banner", &["PATCH"]),
    ("/users/me/reading-progress", &["GET", "POST"]),
    ("/users/me/reading-progress/sync", &["POST"]),
    ("/users/me/reading-progress/chapter/:id", &["GET", "DELETE"]),
    ("/users/me/reading-progress/book/:id", &["GET", "DELETE"]),
    ("/sync", &["POST"]),
    ("/sync/pull", &["GET"]),
    ("/sync/push", &["POST"]),
    ("/book-requests", &["POST"]),
    ("/book-requests/me", &["GET"]),
    ("/books", &["GET"]),
    ("/books/random", &["GET"]),
    ("/books/:id", &["GET"]),
    ("/books/:id/chapters", &["GET"]),
    ("/books/:id/covers", &["GET"]),
    ("/books/:id/infos", &["GET"]),
    ("/books/:id/offline-sync", &["GET"]),
    ("/books/:id/relationships", &["GET"]),
    ("/chapters/:id", &["GET"]),
    ("/chapters/:id/read", &["POST", "DELETE"]),
    ("/chapters/batch/read", &["POST"]),
    ("/chapters/batch/unread", &["POST"]),
    ("/chapters/batch/data", &["POST"]),
    ("/tags", &["GET"]),
    ("/authors", &["GET"]),
    ("/languages", &["GET"]),
    ("/graphql", &["POST"]),
];

/// The methods the api has for `path`, with or without its `/api` prefix. Empty for a path that is
/// not a known route of the api: a file, or one only a test uses.
#[must_use]
pub fn api_methods(path: &str) -> Vec<&'static str> {
    let below = path
        .strip_prefix(PREFIX)
        .filter(|rest| rest.starts_with('/'))
        .unwrap_or(path);
    ROUTES
        .iter()
        .filter(|(route, _)| is_route(route, below))
        .flat_map(|(_, methods)| methods.iter().copied())
        .collect()
}

/// Whether the api answers `method` on `path`, or does not know the path at all.
#[must_use]
pub fn api_allows(method: &str, path: &str) -> bool {
    let methods = api_methods(path);
    methods.is_empty() || methods.contains(&method)
}

/// Express, under the api, takes a trailing slash as nothing.
fn is_route(route: &str, path: &str) -> bool {
    let path = path.strip_suffix('/').unwrap_or(path);
    route.split('/').count() == path.split('/').count()
        && route.split('/').zip(path.split('/')).all(is_segment)
}

fn is_segment((wanted, given): (&str, &str)) -> bool {
    let is_parameter = wanted.starts_with(':');
    wanted == given || (is_parameter && !given.is_empty())
}
