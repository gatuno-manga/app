//! The profile as the server sends it: the JSON of `GET /users/me` and of the two uploads,
//! bare or inside the `{"data": ...}` envelope of the API.

use gatuno_core::UserId;
use serde::Deserialize;
use serde_json::Value;

use crate::domain::{BanState, BanStatus, Profile, Timestamp};

/// The fields the app reads. Every one but the id may be missing.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wire {
    sub: Option<String>,
    #[serde(rename = "id")]
    user_id: Option<String>,
    email: Option<String>,
    roles: Option<Vec<String>>,
    max_weight_sensitive_content: Option<i64>,
    username: Option<String>,
    user_name: Option<String>,
    name: Option<String>,
    profile_image_url: Option<String>,
    profile_banner_url: Option<String>,
    is_banned: Option<bool>,
    suspended_until: Option<String>,
    suspension_reason: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
}

/// The profile in a response body. `None` when the body is not a profile with a user id.
pub(super) fn parse(body: &[u8]) -> Option<Profile> {
    let document: Value = serde_json::from_slice(body).ok()?;
    let wire = Wire::deserialize(unwrapped(&document)).ok()?;
    profile_of(wire)
}

/// What is inside the envelope, or the document itself when it has none.
fn unwrapped(document: &Value) -> &Value {
    document
        .get("data")
        .filter(|data| !data.is_null())
        .unwrap_or(document)
}

fn profile_of(wire: Wire) -> Option<Profile> {
    let user_id = UserId::new(wire.sub.as_deref().or(wire.user_id.as_deref())?).ok()?;
    let ban = ban_of(&wire);
    Some(Profile {
        user_id,
        email: wire.email.unwrap_or_default(),
        name: wire.name,
        username: wire.username.or(wire.user_name),
        avatar_url: wire.profile_image_url.filter(|url| !url.is_empty()),
        banner_url: wire.profile_banner_url.filter(|url| !url.is_empty()),
        roles: wire.roles.unwrap_or_default(),
        max_sensitive_content_weight: wire.max_weight_sensitive_content.unwrap_or(0),
        ban,
        created_at: wire.created_at.map(Timestamp::new),
        updated_at: wire.updated_at.map(Timestamp::new),
    })
}

/// The ban status, when the server says whether the user is banned.
fn ban_of(wire: &Wire) -> Option<BanStatus> {
    let state = if wire.is_banned? {
        BanState::Banned
    } else {
        BanState::NotBanned
    };
    Some(BanStatus {
        state,
        suspended_until: wire.suspended_until.clone().map(Timestamp::new),
        reason: wire.suspension_reason.clone(),
    })
}

#[cfg(test)]
mod tests {
    use gatuno_core::UserId;

    use super::parse;
    use crate::domain::{BanState, BanStatus, Profile, Timestamp};

    const USER: &str = "123e4567-e89b-12d3-a456-426614174000";

    fn full() -> String {
        format!(
            r#"{{"data": {{"id": "{USER}", "email": "ana@example.com", "name": "Ana",
            "username": "ana", "roles": ["admin", "user"], "maxWeightSensitiveContent": 4,
            "profileImageUrl": "https://cdn.example/a.png",
            "profileBannerUrl": "https://cdn.example/b.png", "profileImagePath": "a.png",
            "isBanned": true, "suspendedUntil": "2026-01-02T03:04:05.000Z",
            "suspensionReason": "spam", "createdAt": "2024-05-06T07:08:09.000Z",
            "updatedAt": "2025-05-06T07:08:09.000Z"}}}}"#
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
            ban: Some(BanStatus {
                state: BanState::Banned,
                suspended_until: Some(Timestamp::new("2026-01-02T03:04:05.000Z")),
                reason: Some("spam".to_owned()),
            }),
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
