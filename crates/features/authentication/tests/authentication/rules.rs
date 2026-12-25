//! The rules of the two forms: the ones the api enforces, checked before any request.

use gatuno_authentication::domain::{
    ConfirmationError, EmailError, NewPasswordError, PasswordError, SignInErrors, SignInInput,
    SignInState, SignUpErrors, SignUpInput, SignUpState,
};

use crate::common::{EMAIL, PASSWORD, run_paused, scripted, settle, sign_in_input, sign_up_input};

fn email_error(email: &str) -> Option<EmailError> {
    let input = SignInInput {
        email: email.to_owned(),
        ..sign_in_input()
    };
    input.check().err().and_then(|errors| errors.email)
}

#[test]
fn an_address_the_api_takes_passes() {
    let long = format!("{}@example.com", "a".repeat(64));
    let taken = [
        EMAIL,
        "Ada.Lovelace+manga@mail.example.co.uk",
        "o'brien_{x}@ex-ample.com",
        "joão@exämple.com",
        "ada@example.xn--p1ai",
        "\"ada\"@example.com",
        long.as_str(),
    ];
    for email in taken {
        assert_eq!(email_error(email), None, "{email}");
    }
}

/// Addresses the api refuses, separated by `|`.
const REFUSED: &str = "ada|ada@|@example.com|ada@example|ada@@example.com|a@b@example.com|\
    ada @example.com| ada@example.com|ada@example.com |.ada@example.com|ada.@example.com|\
    a..b@example.com|ada@-example.com|ada@example-.com|ada@exam_ple.com|ada@example..com|\
    ada@example.c|ada@example.1|ada@127.0.0.1|ada<x>@example.com";

#[test]
fn an_address_the_api_refuses_is_a_field_error() {
    let long_local = format!("{}@example.com", "a".repeat(65));
    let long_label = format!("ada@{}.com", "a".repeat(64));
    let long = format!("ada@{}com", "abcdefgh.".repeat(28));
    let refused = REFUSED.split('|');
    for email in refused.chain([&*long_local, &*long_label, &*long]) {
        assert_eq!(email_error(email), Some(EmailError::Malformed), "{email}");
    }
    assert_eq!(email_error(""), Some(EmailError::Missing));
}

fn password_error(password: &str) -> Option<PasswordError> {
    let input = SignInInput {
        password: password.to_owned(),
        ..sign_in_input()
    };
    input.check().err().and_then(|errors| errors.password)
}

#[test]
fn a_sign_in_password_needs_the_length_of_the_api_and_nothing_else() {
    assert_eq!(password_error(""), Some(PasswordError::Missing));
    assert_eq!(password_error("1234567"), Some(PasswordError::TooShort));
    // Seven characters to the api: it counts an emoji once and its selector not at all.
    let wide = "123456\u{2764}\u{fe0f}";
    assert_eq!(password_error(wide), Some(PasswordError::TooShort));
    assert_eq!(password_error("12345678"), None);
    assert_eq!(password_error("        "), None);
}

fn new_password_error(password: &str) -> Option<NewPasswordError> {
    let input = SignUpInput {
        password: password.to_owned(),
        confirmation: password.to_owned(),
        ..sign_up_input()
    };
    input.check().err().and_then(|errors| errors.password)
}

#[test]
fn a_new_password_has_one_error_per_rule() {
    let cases = [
        ("", Some(NewPasswordError::Missing)),
        ("Aa1!567", Some(NewPasswordError::TooShort)),
        ("mypassw0rd!", Some(NewPasswordError::NoUppercase)),
        // `IsStrongPassword` asks for it by default; v0.4.1 did not and got a 400.
        ("MYPASSW0RD!", Some(NewPasswordError::NoLowercase)),
        ("MyPassword!", Some(NewPasswordError::NoDigit)),
        ("MyPassw0rd", Some(NewPasswordError::NoSymbol)),
        // Letters outside A to Z count for no rule.
        ("éÉ1!56789", Some(NewPasswordError::NoUppercase)),
        (PASSWORD, None),
    ];
    for (password, wanted) in cases {
        assert_eq!(new_password_error(password), wanted, "{password}");
    }
}

#[test]
fn every_symbol_the_api_counts_counts() {
    for symbol in "-#!$@£%^&*()_+|~=`{}[]:\";'<>?,./\\ ".chars() {
        let password = format!("MyPassw0rd{symbol}");
        assert_eq!(new_password_error(&password), None, "{symbol}");
    }
}

#[test]
fn the_repeated_password_is_required_and_the_same() {
    let error = |confirmation: &str| {
        let input = SignUpInput {
            confirmation: confirmation.to_owned(),
            ..sign_up_input()
        };
        input.check().err().and_then(|errors| errors.confirmation)
    };
    assert_eq!(error(""), Some(ConfirmationError::Missing));
    assert_eq!(error("MyP@ssw0rD"), Some(ConfirmationError::Mismatch));
    assert_eq!(error(PASSWORD), None);
}

#[test]
fn a_sign_in_form_with_an_error_sends_nothing_and_shows_every_field() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let screen = rig.auth.open_sign_in();
        screen.submit(SignInInput {
            email: "ada".to_owned(),
            password: String::new(),
        });
        settle().await;
        script.assert_quiet();
        let wanted = SignInErrors {
            email: Some(EmailError::Malformed),
            password: Some(PasswordError::Missing),
        };
        assert_eq!(screen.state(), SignInState::invalid(wanted));
        // The next submit starts with no field error.
        screen.submit(sign_in_input());
        assert_eq!(screen.state(), SignInState::busy());
    });
}

#[test]
fn a_sign_up_form_with_an_error_sends_nothing_and_shows_every_field() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let screen = rig.auth.open_sign_up();
        screen.submit(SignUpInput {
            email: String::new(),
            password: "short".to_owned(),
            confirmation: "other".to_owned(),
        });
        settle().await;
        script.assert_quiet();
        let wanted = SignUpErrors {
            email: Some(EmailError::Missing),
            password: Some(NewPasswordError::TooShort),
            confirmation: Some(ConfirmationError::Mismatch),
        };
        assert_eq!(screen.state(), SignUpState::invalid(wanted));
    });
}
