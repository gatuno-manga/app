//! What the two forms send, and the rules checked before any request (`AUTH-C2`, `AUTH-C4`).
//!
//! The rules are the ones the api enforces: `SignInAuthDto` and `SignUpAuthDto`, whose
//! `IsStrongPassword` also asks for a lowercase letter, its default.

use std::fmt;

use crate::domain::email::{self, EmailError};

const MIN_PASSWORD: usize = 8;
/// The symbols the api counts, the space included.
const SYMBOLS: &str = "-#!$@£%^&*()_+|~=`{}[]:\";'<>?,./\\ ";
/// The variation selectors, which the length rule of sign-in does not count.
const VARIATION_SELECTORS: [char; 2] = ['\u{fe0e}', '\u{fe0f}'];

/// What is wrong with the password of sign-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordError {
    /// Nothing was typed.
    Missing,
    /// Fewer than 8 characters: the api refuses it before it looks for the account.
    TooShort,
}

/// The first rule the password of a sign-up breaks (`AUTH-C4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewPasswordError {
    /// Nothing was typed.
    Missing,
    /// Fewer than 8 characters.
    TooShort,
    /// No letter A to Z.
    NoUppercase,
    /// No letter a to z.
    NoLowercase,
    /// No digit 0 to 9.
    NoDigit,
    /// No symbol.
    NoSymbol,
}

/// What is wrong with the repeated password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmationError {
    /// Nothing was typed.
    Missing,
    /// It is not the password.
    Mismatch,
}

/// The field errors of sign-in.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SignInErrors {
    /// The email field.
    pub email: Option<EmailError>,
    /// The password field.
    pub password: Option<PasswordError>,
}

/// The field errors of sign-up.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SignUpErrors {
    /// The email field.
    pub email: Option<EmailError>,
    /// The password field.
    pub password: Option<NewPasswordError>,
    /// The repeated password.
    pub confirmation: Option<ConfirmationError>,
}

/// An email and a password that passed the rules. It never prints either, and it is not `Clone`,
/// so the one password it holds can be wiped ([`Account::password_mut`]).
#[derive(PartialEq, Eq)]
pub struct Account {
    email: String,
    password: String,
}

impl Account {
    /// The email, as typed.
    #[must_use]
    pub fn email(&self) -> &str {
        &self.email
    }

    /// The password. The only way to read it.
    #[must_use]
    pub fn expose_password(&self) -> &str {
        &self.password
    }

    /// The password, for whoever holds the account to wipe it.
    pub const fn password_mut(&mut self) -> &mut String {
        &mut self.password
    }
}

impl fmt::Debug for Account {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Account(<redacted>)")
    }
}

/// The sign-in form as typed. It never prints its values.
#[derive(Clone)]
pub struct SignInInput {
    /// The email field.
    pub email: String,
    /// The password field.
    pub password: String,
}

impl fmt::Debug for SignInInput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SignInInput(<redacted>)")
    }
}

impl SignInInput {
    /// Checks the form.
    ///
    /// # Errors
    /// The error of each field that breaks a rule.
    pub fn check(&self) -> Result<Account, SignInErrors> {
        let errors = SignInErrors {
            email: email::check(&self.email),
            password: password_error(&self.password),
        };
        let account = Account {
            email: self.email.clone(),
            password: self.password.clone(),
        };
        (errors == SignInErrors::default())
            .then_some(account)
            .ok_or(errors)
    }
}

/// The sign-up form as typed. It never prints its values.
#[derive(Clone)]
pub struct SignUpInput {
    /// The email field.
    pub email: String,
    /// The password field.
    pub password: String,
    /// The repeated password.
    pub confirmation: String,
}

impl fmt::Debug for SignUpInput {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SignUpInput(<redacted>)")
    }
}

impl SignUpInput {
    /// Checks the form.
    ///
    /// # Errors
    /// The error of each field that breaks a rule.
    pub fn check(&self) -> Result<Account, SignUpErrors> {
        let errors = SignUpErrors {
            email: email::check(&self.email),
            password: new_password_error(&self.password),
            confirmation: confirmation_error(&self.confirmation, &self.password),
        };
        let account = Account {
            email: self.email.clone(),
            password: self.password.clone(),
        };
        (errors == SignUpErrors::default())
            .then_some(account)
            .ok_or(errors)
    }
}

fn password_error(password: &str) -> Option<PasswordError> {
    let counted = password
        .chars()
        .filter(|letter| !VARIATION_SELECTORS.contains(letter))
        .count();
    if password.is_empty() {
        Some(PasswordError::Missing)
    } else {
        (counted < MIN_PASSWORD).then_some(PasswordError::TooShort)
    }
}

/// The first broken rule, in the order v0.4.1 checks them. The api counts UTF-16 units here.
fn new_password_error(password: &str) -> Option<NewPasswordError> {
    let short = password.encode_utf16().count() < MIN_PASSWORD;
    let plain = !password.contains(|letter| SYMBOLS.contains(letter));
    let lacks = |rule: fn(&char) -> bool| !password.chars().any(|letter| rule(&letter));
    let rules = [
        (password.is_empty(), NewPasswordError::Missing),
        (short, NewPasswordError::TooShort),
        (
            lacks(char::is_ascii_uppercase),
            NewPasswordError::NoUppercase,
        ),
        (
            lacks(char::is_ascii_lowercase),
            NewPasswordError::NoLowercase,
        ),
        (lacks(char::is_ascii_digit), NewPasswordError::NoDigit),
        (plain, NewPasswordError::NoSymbol),
    ];
    rules
        .into_iter()
        .find_map(|(broken, error)| broken.then_some(error))
}

fn confirmation_error(confirmation: &str, password: &str) -> Option<ConfirmationError> {
    if confirmation.is_empty() {
        Some(ConfirmationError::Missing)
    } else {
        (confirmation != password).then_some(ConfirmationError::Mismatch)
    }
}
