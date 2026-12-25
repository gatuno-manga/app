//! The GraphQL call: one `POST` to [`endpoint::GRAPHQL`] through the request path of the client,
//! so the origin rule, the retry after a 401, the generation rule, the timeouts and the "no
//! server" state are those of every other request. This module only writes the request body and
//! reads the answer.

use bytes::Bytes;
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};

use crate::client::Http;
use crate::constants::endpoint;
use crate::error::HttpError;
use crate::response::Response;

/// The media type of the request body and of the answer asked for.
const JSON: &str = "application/json";

/// The request body.
#[derive(Debug, Serialize)]
struct Call<'call, V: ?Sized> {
    query: &'call str,
    variables: &'call V,
}

/// The `errors` of an answer, read before its `data`: an answer with errors may hold a part of
/// the data, or none, and neither is a result. Every other member is skipped.
#[derive(Debug, Deserialize)]
struct Errors {
    errors: Option<Vec<IgnoredAny>>,
}

/// The `data` of an answer without errors, read from the same bytes as the caller's type.
#[derive(Debug, Deserialize)]
#[serde(bound(deserialize = "T: DeserializeOwned"))]
struct Data<T> {
    /// Read through a function so a missing member is an error also for a type that accepts
    /// `null`.
    #[serde(deserialize_with = "T::deserialize")]
    data: T,
}

impl Http {
    /// Sends a GraphQL operation with its variables and returns the `data` of the answer.
    ///
    /// The call is a `POST` to [`endpoint::GRAPHQL`] and fails like any other request of the
    /// client. On top of that, a 2xx answer is a failure when it lists errors, also beside a
    /// part of the data, and when it is not a GraphQL answer holding the data asked for. A
    /// `data` of `null` without errors is a result only for a `T` that accepts `null`, such as
    /// an `Option`; an answer with no `data` member never is.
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
        let response = self.post_call(query, variables).await?;
        decode(response.body())
    }

    /// [`Http::graphql`] for a caller that can use the part of the data an answer with errors
    /// carries: the one that asks for many records in one call, where one failing resolver must
    /// not fail the others (#570). The answer says whether it was whole.
    ///
    /// The call fails like [`Http::graphql`], except that an answer that lists errors beside
    /// data of the type asked for is a result. Errors with no such data are still
    /// [`HttpError::Graphql`].
    ///
    /// # Errors
    /// As [`Http::graphql`].
    pub async fn graphql_partial<V, T>(
        &self,
        query: &str,
        variables: &V,
    ) -> Result<Answer<T>, HttpError>
    where
        V: Serialize + Sync + ?Sized,
        T: DeserializeOwned,
    {
        let response = self.post_call(query, variables).await?;
        decode_partial(response.body())
    }

    async fn post_call<V>(&self, query: &str, variables: &V) -> Result<Response, HttpError>
    where
        V: Serialize + Sync + ?Sized,
    {
        let body = encode(query, variables)?;
        self.post(endpoint::GRAPHQL)
            .header("content-type", JSON)
            .header("accept", JSON)
            .body(body)
            .refusal_in_body()
            .send()
            .await
    }
}

/// Whether an answer was whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolved {
    /// The answer lists no error.
    Whole,
    /// The answer lists errors beside its data: some of the data may be missing or `null`.
    Partial,
}

/// The data of an answer of [`Http::graphql_partial`], and whether it was whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer<T> {
    /// The `data` member.
    pub data: T,
    /// Whether the answer listed errors.
    pub resolved: Resolved,
}

fn encode<V: Serialize + ?Sized>(query: &str, variables: &V) -> Result<Bytes, HttpError> {
    serde_json::to_vec(&Call { query, variables })
        .map(Bytes::from)
        .map_err(|_| HttpError::InvalidRequest)
}

/// The answer is a JSON object. serde would read a struct from an array too.
fn is_object(body: &[u8]) -> bool {
    body.trim_ascii_start().first() == Some(&b'{')
}

/// Reads the `errors` of an answer; the answer must be a JSON object.
fn resolved_of(body: &[u8]) -> Result<Resolved, HttpError> {
    let object = Some(body).filter(|bytes| is_object(bytes));
    let listed: Errors = object
        .and_then(|bytes| serde_json::from_slice(bytes).ok())
        .ok_or(HttpError::Malformed)?;
    let failed = listed.errors.is_some_and(|errors| !errors.is_empty());
    Ok(if failed {
        Resolved::Partial
    } else {
        Resolved::Whole
    })
}

fn decode<T: DeserializeOwned>(body: &[u8]) -> Result<T, HttpError> {
    match resolved_of(body)? {
        Resolved::Partial => Err(HttpError::Graphql),
        Resolved::Whole => serde_json::from_slice(body)
            .map(|answer: Data<T>| answer.data)
            .map_err(|_| HttpError::Malformed),
    }
}

fn decode_partial<T: DeserializeOwned>(body: &[u8]) -> Result<Answer<T>, HttpError> {
    let resolved = resolved_of(body)?;
    let read = serde_json::from_slice(body).map(|answer: Data<T>| answer.data);
    match (read, resolved) {
        (Ok(data), _) => Ok(Answer { data, resolved }),
        (Err(_), Resolved::Partial) => Err(HttpError::Graphql),
        (Err(_), Resolved::Whole) => Err(HttpError::Malformed),
    }
}
