//! The profile as the server sends it: the JSON of `GET /users/me` and of the two uploads,
//! bare or inside the `{"data": ...}` envelope of the API.

use gatuno_core::UserId;
use serde_json::Value;

use crate::domain::{BanState, BanStatus, Profile, Timestamp};

/// The profile in a response body. `None` when the body is not a profile with a user id.
///
/// The shape is `toUserProfile` of the api (`users/application/mappers/user-resources.mapper.ts`):
/// `roles` holds role objects (`{"id", "name", "maxWeightSensitiveContent"}`), not names. Each
/// field is read on its own, so a field of a type the app does not expect counts as missing
/// and never fails the whole profile; only the user id is required.
pub(super) fn parse(body: &[u8]) -> Option<Profile> {
    let document: Value = serde_json::from_slice(body).ok()?;
    profile_of(unwrapped(&document))
}

/// What is inside the envelope, or the document itself when it has none.
fn unwrapped(document: &Value) -> &Value {
    document
        .get("data")
        .filter(|data| !data.is_null())
        .unwrap_or(document)
}

fn text(wire: &Value, key: &str) -> Option<String> {
    wire.get(key)?.as_str().map(str::to_owned)
}

fn flag(wire: &Value, key: &str) -> Option<bool> {
    wire.get(key)?.as_bool()
}

/// The names of the roles: from role objects, and from bare names a server might send. An entry
/// that is neither, or has no name, is left out.
fn roles_of(wire: &Value) -> Vec<String> {
    let Some(roles) = wire.get("roles").and_then(Value::as_array) else {
        return Vec::new();
    };
    roles
        .iter()
        .filter_map(|role| match role {
            Value::String(name) => Some(name.clone()),
            other => other.get("name")?.as_str().map(str::to_owned),
        })
        .filter(|name| !name.is_empty())
        .collect()
}

fn profile_of(wire: &Value) -> Option<Profile> {
    let raw = text(wire, "sub").or_else(|| text(wire, "id"))?;
    let user_id = UserId::new(&raw).ok()?;
    let non_empty = |key| text(wire, key).filter(|url| !url.is_empty());
    Some(Profile {
        user_id,
        email: text(wire, "email").unwrap_or_default(),
        name: text(wire, "name"),
        username: text(wire, "username").or_else(|| text(wire, "userName")),
        avatar_url: non_empty("profileImageUrl"),
        banner_url: non_empty("profileBannerUrl"),
        roles: roles_of(wire),
        max_sensitive_content_weight: wire
            .get("maxWeightSensitiveContent")
            .and_then(Value::as_i64)
            .unwrap_or(0),
        ban: ban_of(wire),
        created_at: text(wire, "createdAt").map(Timestamp::new),
        updated_at: text(wire, "updatedAt").map(Timestamp::new),
    })
}

/// The ban status, when the server says whether the user is banned.
fn ban_of(wire: &Value) -> Option<BanStatus> {
    let state = if flag(wire, "isBanned")? {
        BanState::Banned
    } else {
        BanState::NotBanned
    };
    Some(BanStatus {
        state,
        suspended_until: text(wire, "suspendedUntil").map(Timestamp::new),
        reason: text(wire, "suspensionReason"),
    })
}

#[cfg(test)]
mod tests {
    use gatuno_core::UserId;

    use super::parse;
    use crate::domain::{BanState, BanStatus, Profile, Timestamp};

    const USER: &str = "123e4567-e89b-12d3-a456-426614174000";

    /// The `data` of `GET /users/me` as the api sends it, from `toUserProfile` of
    /// gatuno-manga/api at 1bddf0d48a1db8288c8bfcd128ac03ac799d8cee: `roles` are `Role` objects.
    fn full() -> String {
        format!(
            r#"{{"data": {{"id": "{USER}", "userName": "ana", "name": "Ana",
            "email": "ana@example.com",
            "roles": [{{"id": "r1", "name": "admin", "maxWeightSensitiveContent": 4}},
                      {{"id": "r2", "name": "user", "maxWeightSensitiveContent": 0}}],
            "permissions": ["profile:view"], "maxWeightSensitiveContent": 4,
            "profileImagePath": "a.png", "profileImageMetadata": null,
            "profileImageUrl": "https://cdn.example/a.png",
            "profileBannerPath": null, "profileBannerMetadata": null,
            "profileBannerUrl": "https://cdn.example/b.png",
            "preferredLanguage": "pt-BR", "contentLanguages": ["pt-BR"], "preferences": {{}},
            "createdAt": "2024-05-06T07:08:09.000Z",
            "updatedAt": "2025-05-06T07:08:09.000Z"}}, "meta": null, "links": null}}"#
        )
    }

    fn expected() -> Profile {
        Profile {
            user_id: UserId::new(USER).unwrap(),
            email: "ana@example.com".to_owned(),
            name: Some("Ana".to_owned()),
            username: Some("ana".to_owned()),
            avatar_url: Some("https://cdn.example/a.png".to_owned()),
            banner_url: Some("https://cdn.example/b.png".to_owned()),
            roles: vec!["admin".to_owned(), "user".to_owned()],
            max_sensitive_content_weight: 4,
            ban: None,
            created_at: Some(Timestamp::new("2024-05-06T07:08:09.000Z")),
            updated_at: Some(Timestamp::new("2025-05-06T07:08:09.000Z")),
        }
    }

    #[test]
    fn every_field_of_the_profile_is_read_from_the_envelope() {
        assert_eq!(parse(full().as_bytes()), Some(expected()));
    }

    #[test]
    fn a_bare_profile_with_only_an_id_reads_with_the_defaults() {
        let profile = parse(format!(r#"{{"sub": "{USER}", "userName": "ana"}}"#).as_bytes());
        let profile = profile.unwrap();
        assert_eq!(profile.user_id.as_str(), USER);
        assert_eq!(profile.email, "");
        assert_eq!(profile.username.as_deref(), Some("ana"));
        assert!(profile.roles.is_empty());
        assert_eq!(profile.max_sensitive_content_weight, 0);
        assert_eq!((profile.ban, profile.created_at), (None, None));
    }

    #[test]
    fn an_empty_image_url_is_no_image() {
        let body = format!(r#"{{"id": "{USER}", "profileImageUrl": "", "isBanned": false}}"#);
        let profile = parse(body.as_bytes()).unwrap();
        assert_eq!(profile.avatar_url, None);
        assert_eq!(profile.ban.unwrap().state, BanState::NotBanned);
    }

    #[test]
    fn a_ban_the_server_reports_is_read() {
        let body = format!(
            r#"{{"id": "{USER}", "isBanned": true, "suspendedUntil": "2026-01-02T03:04:05.000Z",
            "suspensionReason": "spam"}}"#
        );
        assert_eq!(
            parse(body.as_bytes()).unwrap().ban,
            Some(BanStatus {
                state: BanState::Banned,
                suspended_until: Some(Timestamp::new("2026-01-02T03:04:05.000Z")),
                reason: Some("spam".to_owned()),
            })
        );
    }

    #[test]
    fn a_role_is_read_by_name_and_an_odd_entry_is_left_out() {
        let body = format!(
            r#"{{"id": "{USER}", "roles": [{{"name": "admin"}}, "legacy", {{"id": "x"}},
            {{"name": 7}}, null, 3, {{"name": ""}}]}}"#
        );
        let profile = parse(body.as_bytes()).unwrap();
        assert_eq!(profile.roles, ["admin", "legacy"]);
    }

    #[test]
    fn an_optional_field_of_the_wrong_type_is_missing_and_does_not_refuse_the_profile() {
        let body = format!(
            r#"{{"id": "{USER}", "email": 5, "name": ["Ana"], "userName": {{}}, "roles": "admin",
            "maxWeightSensitiveContent": "four", "profileImageUrl": 1, "isBanned": "yes",
            "createdAt": 20240506, "preferences": 3, "somethingNew": {{"a": [1]}}}}"#
        );
        let profile = parse(body.as_bytes()).unwrap();
        assert_eq!(profile.user_id.as_str(), USER);
        assert_eq!(profile.email, "");
        assert_eq!(
            (profile.name, profile.username, profile.avatar_url),
            (None, None, None)
        );
        assert!(profile.roles.is_empty());
        assert_eq!(profile.max_sensitive_content_weight, 0);
        assert_eq!((profile.ban, profile.created_at), (None, None));
    }

    #[test]
    fn a_body_that_is_no_profile_is_refused() {
        let bodies = [
            "",
            "not json",
            "[]",
            r#"{"data": {"email": "ana@example.com"}}"#,
            r#"{"id": "not-a-uuid"}"#,
            r#"{"data": "text"}"#,
        ];
        assert_eq!(
            bodies.map(|body| parse(body.as_bytes())),
            [const { None }; 6]
        );
    }
}
