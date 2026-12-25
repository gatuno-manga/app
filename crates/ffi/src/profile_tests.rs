//! The mapping of the state of the profile page to what crosses the FFI.

use gatuno_account::ImageKind;
use gatuno_profile::domain as model;

use super::{
    ProfileEditing, ProfileIdentity, ProfileImageKind, ProfileImageLimits, ProfileState,
    ProfileUploadFailure, ProfileUploadReason, ProfileUploadStart, ProfileUploadStatus,
};

fn state(identity: model::Identity) -> model::State {
    model::State {
        identity,
        editing: model::Editing::Available,
        avatar_upload: model::UploadStatus::Uploading,
        banner_upload: model::UploadStatus::Idle,
        avatar_ended: Some(model::UploadId::new(1)),
        banner_ended: Some(model::UploadId::new(2)),
        failure: Some(model::Failure {
            kind: ImageKind::Banner,
            reason: model::FailureReason::TooLarge {
                limit_megabytes: 10,
            },
        }),
        avatar_limits: model::ImageLimits::of(ImageKind::Avatar),
        banner_limits: model::ImageLimits::of(ImageKind::Banner),
    }
}

const fn limits(max_width: u32) -> ProfileImageLimits {
    ProfileImageLimits {
        max_width,
        jpeg_quality: 85,
    }
}

fn known() -> model::Identity {
    model::Identity::Known(model::Known {
        display_name: "Ana".to_owned(),
        email: "ana@example.com".to_owned(),
        avatar_url: Some("https://cdn.example/a.png".to_owned()),
        banner_url: Some("https://cdn.example/b.png".to_owned()),
    })
}

fn crossed() -> ProfileState {
    ProfileState {
        identity: ProfileIdentity::Known {
            display_name: "Ana".to_owned(),
            email: "ana@example.com".to_owned(),
            avatar_url: Some("https://cdn.example/a.png".to_owned()),
            banner_url: Some("https://cdn.example/b.png".to_owned()),
        },
        editing: ProfileEditing::Available,
        avatar_upload: ProfileUploadStatus::Uploading,
        banner_upload: ProfileUploadStatus::Idle,
        avatar_ended: Some(model::UploadId::new(1)),
        banner_ended: Some(model::UploadId::new(2)),
        failure: Some(ProfileUploadFailure {
            kind: ProfileImageKind::Banner,
            reason: ProfileUploadReason::TooLarge {
                limit_megabytes: 10,
            },
        }),
        avatar_limits: limits(1024),
        banner_limits: limits(2048),
    }
}

#[test]
fn every_field_of_the_state_crosses() {
    let mapped = ProfileState::from(&state(known()));
    assert_eq!(mapped, crossed());
}

#[test]
fn an_identity_with_nothing_to_show_maps() {
    let identities = [
        model::Identity::Guest,
        model::Identity::Loading,
        model::Identity::Unnamed,
    ];
    let mapped = identities.map(|identity| ProfileIdentity::from(&identity));
    let wanted = [
        ProfileIdentity::Guest,
        ProfileIdentity::Loading,
        ProfileIdentity::Unnamed,
    ];
    assert_eq!(mapped, wanted);
}

#[test]
fn every_reason_and_kind_maps() {
    let reasons = [
        model::FailureReason::UnsupportedType,
        model::FailureReason::Forbidden,
        model::FailureReason::Network,
        model::FailureReason::Unknown,
    ];
    let wanted = [
        ProfileUploadReason::UnsupportedType,
        ProfileUploadReason::Forbidden,
        ProfileUploadReason::Network,
        ProfileUploadReason::Unknown,
    ];
    assert_eq!(reasons.map(ProfileUploadReason::from), wanted);
    let kinds = [ProfileImageKind::Avatar, ProfileImageKind::Banner];
    let crossed = kinds.map(|kind| ProfileImageKind::from(ImageKind::from(kind)));
    assert_eq!(crossed, kinds);
}

#[test]
fn a_started_upload_crosses_with_its_id() {
    let upload_id = model::UploadId::new(7);
    let started = ProfileUploadStart::from(model::Admission::Started(upload_id));
    assert_eq!(started, ProfileUploadStart::Started { upload_id });
    let ignored = ProfileUploadStart::from(model::Admission::Ignored);
    assert_eq!(ignored, ProfileUploadStart::Ignored);
}

#[test]
fn the_debug_text_of_a_state_has_neither_the_name_nor_the_email() {
    let inside = state(known());
    let text = format!("{inside:?} {:?}", ProfileState::from(&inside));
    assert!(
        !text.contains("Ana") && !text.contains("example.com"),
        "{text}"
    );
}
