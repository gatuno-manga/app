//! The two forms of an answer with one value: bare, which is what the api v2.7.0 sends for a book,
//! a chapter, the tags and the authors, and in `{"data": value, "meta", "links"}`, which its
//! `DataEnvelopeInterceptor` makes on other routes and may make on these one day (#989).

use serde::Deserialize;
use serde::de::{DeserializeOwned, Deserializer, Error};

#[derive(Deserialize)]
#[serde(untagged)]
enum Body<T> {
    Bare(T),
    Enveloped { data: T },
}

/// The value of an answer. `None` when the body holds none in either form.
pub(super) fn value_in<T: DeserializeOwned>(body: &[u8]) -> Option<T> {
    match serde_json::from_slice(body).ok()? {
        Body::Bare(value) | Body::Enveloped { data: value } => Some(value),
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Decimal {
    Number(f64),
    Text(String),
}

/// A number that `GET /chapters/:id` sends as the text of a database decimal (`"1.00000"`), and
/// the chapter list as a number.
pub(super) fn decimal<'de, D: Deserializer<'de>>(from: D) -> Result<f64, D::Error> {
    match Decimal::deserialize(from)? {
        Decimal::Number(number) => Ok(number),
        Decimal::Text(text) => text.parse().map_err(Error::custom),
    }
}
