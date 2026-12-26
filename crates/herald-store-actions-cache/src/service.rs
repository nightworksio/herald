use herald_core::itself::USER_AGENT;
use herald_ports::{Answered as _, Answering as _, Outbound, StoreError};
use herald_records::Wrote;
use lunarlight_ci::results::{
    Reservation, ResultsError, ResultsKind, Signed, read_finalized, read_lookup, read_reserved,
};
use lunarlight_http::{Http, Request, Response};
use lunarlight_secret::{Secret, SecretText};
use serde::{Deserialize, Serialize};

use crate::cache::{CacheRecords, Generation};
use crate::mode::denied;

/// The version every generation is saved under: the SHA-256 of
/// `herald/actions-cache/v1`.
const VERSION: &str = "514567f3aac3eee4eded2f7416de16186bc488fbfc99341324de7a200c712123";
/// The service, as its errors name it.
const CACHE: &str = "the Actions cache";
/// What a method of the service answers, as its errors name it.
const ANSWER: &str = "the Actions cache's answer";
/// The name a signed URL is redacted under.
const SIGNED: &str = "the Actions cache's signed URL";
/// Why a blob URL is asked nothing.
const NOT_HTTPS: &str = "the Actions cache named a blob URL that is not HTTPS";
/// Why an answer of the service is not read.
const UNREAD: &str = "it is not the JSON its method answers";
/// The media type a generation is put as.
const BYTES: &str = "application/octet-stream";

fn encoded(what: &str, value: &impl Serialize) -> Result<Vec<u8>, StoreError> {
    serde_json::to_vec(value).map_err(|error| StoreError::unreadable(what, error))
}

/// Whether the service did what it was asked, in its own words: an answer
/// that leaves `ok` out is not read as one that says no.
#[derive(Deserialize)]
struct Said {
    ok: bool,
}

/// None, where `response` to a lookup says in so many words that the cache
/// holds no generation.
///
/// # Errors
///
/// Where it does not: records taken as empty would be announced again.
fn none_held(response: &Response) -> Result<Option<Generation>, StoreError> {
    match serde_json::from_slice(response.whole()) {
        Ok(Said { ok: false }) => Ok(None),
        _ => Err(StoreError::unreadable(ANSWER, UNREAD)),
    }
}

/// `error` of an answer of the service, in herald's words.
fn unread(error: &ResultsError) -> StoreError {
    match (error.reason(), error.status()) {
        (ResultsKind::Refused, Some(status)) => StoreError::answered(CACHE, status),
        (ResultsKind::Address, _) => StoreError::unavailable(NOT_HTTPS),
        _ => StoreError::unreadable(ANSWER, UNREAD),
    }
}

/// `response` of a blob URL, where it succeeded.
fn succeeded(response: Response) -> Result<Response, StoreError> {
    if response.succeeded() {
        Ok(response)
    } else {
        Err(StoreError::answered(CACHE, response.status))
    }
}

impl<H: Http + Send> CacheRecords<'_, H> {
    fn key(&self, number: u64) -> String {
        format!("{}-{number:020}", self.cache.prefix)
    }

    /// The answer to `request` of the service, which is sent once, as
    /// ADR-0125 sends no `POST` again but a GraphQL query, and read as far
    /// as the config lets any answer be read.
    async fn call(&self, request: Request) -> Result<Response, StoreError> {
        let request = Request {
            repeatable: false,
            ..request
        }
        .identified(USER_AGENT)
        .at_most(Outbound::BODY_MOST);
        self.service
            .answer(request)
            .await
            .map_err(StoreError::unavailable)
    }

    /// The answer to `request` of the blob at `address`, which is HTTPS and
    /// is shown under herald's name for it.
    async fn blob(&self, address: &Signed, request: Request) -> Result<Response, StoreError> {
        let origin = address.origin();
        if !origin.starts_with("https://") {
            return Err(StoreError::unavailable(NOT_HTTPS));
        }
        let http = (self.blobs)(&origin).map_err(StoreError::unavailable)?;
        let url = Secret::named(SIGNED, address.expose().expose().clone());
        let request = Request {
            url: SecretText::secret(url),
            ..request
        };
        let response = http
            .answer(request)
            .await
            .map_err(StoreError::unavailable)?;
        succeeded(response)
    }

    /// The newest generation, if the cache holds one.
    pub(crate) async fn latest(&self) -> Result<Option<Generation>, StoreError> {
        let prefix = format!("{}-", self.cache.prefix);
        let lookup = self.cache.results.lookup(&prefix, &[&prefix], VERSION);
        let response = self.call(lookup).await?;
        let Some(hit) = read_lookup(&response).map_err(|error| unread(&error))? else {
            return none_held(&response);
        };
        let number: u64 = hit
            .key()
            .strip_prefix(&prefix)
            .and_then(|number| number.parse().ok())
            .ok_or_else(|| {
                StoreError::unreadable(hit.key(), "not a generation of herald's records")
            })?;
        let address = hit.address();
        let downloaded = self
            .blob(address, address.download(Outbound::BODY_MOST))
            .await?;
        let mut generation: Generation = serde_json::from_slice(downloaded.whole())
            .map_err(|error| StoreError::unreadable(hit.key(), error))?;
        generation.number = number;
        Ok(Some(generation))
    }

    /// Saves `generation` as the cache's next entry, unless another run saved
    /// that generation first.
    pub(crate) async fn publish(&self, generation: &Generation) -> Result<Wrote, StoreError> {
        let key = self.key(generation.number);
        let results = &self.cache.results;
        let response = self.call(results.reserve(&key, VERSION)).await?;
        let address = match read_reserved(&response).map_err(|error| unread(&error))? {
            Reservation::Upload(address) => address,
            Reservation::Denied => return Err(StoreError::refused(denied())),
            _ => return Ok(Wrote::Conflict),
        };
        let bytes = encoded("the cache's generation", generation)?;
        let size = bytes.len() as u64;
        self.blob(&address, address.upload(bytes, BYTES)).await?;
        let response = self.call(results.finalize(&key, VERSION, size)).await?;
        match read_finalized(&response) {
            Ok(_) => Ok(Wrote::Written),
            Err(error) if error.reason() == ResultsKind::NotKept => Err(StoreError::unavailable(
                format_args!("the Actions cache did not keep {key}"),
            )),
            Err(error) => Err(unread(&error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde::Serializer;
    use serde::ser::Error;

    use super::*;

    struct Unwritable;

    impl Serialize for Unwritable {
        fn serialize<S: Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
            Err(S::Error::custom("no JSON for this"))
        }
    }

    #[test]
    fn a_value_with_no_json_is_refused_as_corrupt() {
        assert!(matches!(
            encoded("the generation", &Unwritable),
            Err(StoreError::Corrupt { reason }) if reason == "the generation: no JSON for this"
        ));
    }
}
