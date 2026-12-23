//! The GraphQL call: one `POST` to [`endpoint::GRAPHQL`] through the request path of the client,
//! so the origin rule, the retry after a 401, the generation rule, the timeouts and the "no
//! server" state are those of every other request. This module only writes the request body and
//! reads the answer.

use bytes::Bytes;
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::client::Http;
use crate::constants::endpoint;
use crate::error::HttpError;

/// The media type of the request body and of the answer asked for.
const JSON: &str = "application/json";

/// The request body.
#[derive(Debug, Serialize)]
struct Call<'call, V: ?Sized> {
    query: &'call str,
    variables: &'call V,
}

/// The answer. `data` stays untyped until `errors` is known to be empty: an answer with errors
/// may hold a part of the data, or none, and neither is a result.
#[derive(Debug, Deserialize)]
struct Answer {
    data: Option<Value>,
    errors: Option<Vec<IgnoredAny>>,
}

impl Http {
    /// Sends a GraphQL operation with its variables and returns the `data` of the answer.
    ///
    /// The call is a `POST` to [`endpoint::GRAPHQL`] and fails like any other request of the
    /// client. On top of that, a 2xx answer is a failure when it lists errors, also beside a
    /// part of the data, and when it is not a GraphQL answer holding the data asked for.
    ///
    /// # Errors
    /// [`HttpError`]: [`HttpError::InvalidRequest`] when the variables cannot be written as
    /// JSON (nothing is sent), [`HttpError::Graphql`] when the answer lists errors,
    /// [`HttpError::Malformed`] when the answer cannot be read, and every failure of
    /// [`crate::RequestBuilder::send`].
    pub async fn graphql<V, T>(&self, query: &str, variables: &V) -> Result<T, HttpError>
    where
        V: Serialize + Sync + ?Sized,
        T: DeserializeOwned,
    {
        let body = encode(query, variables)?;
        let response = self
            .post(endpoint::GRAPHQL)
            .header("content-type", JSON)
            .header("accept", JSON)
            .body(body)
            .send()
            .await?;
        decode(response.body())
    }
}

fn encode<V: Serialize + ?Sized>(query: &str, variables: &V) -> Result<Bytes, HttpError> {
    serde_json::to_vec(&Call { query, variables })
        .map(Bytes::from)
        .map_err(|_| HttpError::InvalidRequest)
}

fn decode<T: DeserializeOwned>(body: &[u8]) -> Result<T, HttpError> {
    let answer: Answer = serde_json::from_slice(body).map_err(|_| HttpError::Malformed)?;
    if answer.errors.is_some_and(|errors| !errors.is_empty()) {
        return Err(HttpError::Graphql);
    }
    answer
        .data
        .and_then(|data| serde_json::from_value(data).ok())
        .ok_or(HttpError::Malformed)
}
