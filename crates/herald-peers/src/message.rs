//! Herald's HTTP message signatures: Lunarlight's RFC 9421 signatures, by
//! Ed25519, tagged and labelled as herald's, made over a message herald
//! holds as its method, URL, status and fields, and what a receiver
//! demands of one it is shown.

use std::fmt;

use herald_core::Address;
use jiff::{SignedDuration, Timestamp};
use lunarlight_crypto::Algorithm;
use lunarlight_http::Headers;
use lunarlight_signature::message::{
    self, BaseError, Component, Demands, Input, Pick, Refused, Request,
};

/// The label herald's signature takes in both fields.
pub const LABEL: &str = "herald";
/// The tag herald's signature carries, by which a receiver finds it among
/// others.
const TAG: &str = "herald";
/// The algorithm herald signs with, as RFC 9421 names it.
const ED25519: Option<&str> = Algorithm::Ed25519.http();

/// The message a signature is made or checked over: a request, or a
/// response with the URL and method of the request it answers.
#[derive(Debug, Clone, Copy)]
pub struct Message<'a> {
    /// The request's method.
    pub method: &'a str,
    /// The request's full URL.
    pub url: &'a str,
    /// The response's status code, for a response.
    pub status: Option<u16>,
    /// The message's fields, in order, each name in any case.
    pub fields: &'a [(String, String)],
}

impl Message<'_> {
    /// Every line of the field `name`, each trimmed, joined by `, `, as a
    /// signature covers it; nothing where it was not sent.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<String> {
        joined(self.fields, name)
    }

    /// The signature base of the message `input` covers.
    ///
    /// # Errors
    ///
    /// As [`Input::base`], and [`BaseError::Target`] where a part derived
    /// from the URL is covered and the URL is no address with a host.
    pub fn base(&self, input: &Input) -> Result<Vec<u8>, BaseError> {
        if input.components().iter().any(addressed) && Address::parse(self.url).is_none() {
            return Err(BaseError::Target);
        }
        let headers = Headers::received(self.fields.iter().cloned());
        let unsent = Headers::new();
        let request = |headers| Request {
            method: self.method,
            target: self.url,
            headers,
        };
        let message = match self.status {
            Some(status) => message::Message::Response {
                status,
                headers: &headers,
                request: Some(request(&unsent)),
            },
            None => message::Message::Request(request(&headers)),
        };
        Ok(input.base(&message)?.expose().clone())
    }
}

/// Whether `component` is derived from the request's URL.
fn addressed(component: &Component) -> bool {
    match component {
        Component::Request(component) => addressed(component),
        Component::TargetUri
        | Component::Authority
        | Component::Scheme
        | Component::Path
        | Component::Query => true,
        _ => false,
    }
}

/// Every value of the field `name` among `fields`, each trimmed, joined by
/// `, `; nothing where it was not sent.
pub(crate) fn joined(fields: &[(String, String)], name: &str) -> Option<String> {
    let values: Vec<&str> = fields
        .iter()
        .filter(|(held, _)| held.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim_matches([' ', '\t']))
        .collect();
    (!values.is_empty()).then(|| values.join(", "))
}

/// What one of herald's signatures covers: the parts of the message, when
/// it was made, when it expires, a nonce where it changes anything, and
/// the key's id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Covered {
    /// The parts of the message, in order.
    pub components: Vec<Component>,
    /// When it was made.
    pub created: Timestamp,
    /// When it expires.
    pub expires: Timestamp,
    /// A value never used twice, for a request that changes anything.
    pub nonce: Option<String>,
    /// The id of the key that signs it.
    pub keyid: String,
}

impl Covered {
    /// It as a signature's input: its parts, then `created`, `expires`,
    /// any `nonce`, `keyid`, `alg` and `tag`, in that order.
    #[must_use]
    pub fn input(&self) -> Input {
        let input = Input::new(self.components.iter().cloned())
            .with_created(self.created)
            .with_expires(self.expires);
        let input = match &self.nonce {
            Some(nonce) => input.with_nonce(nonce),
            None => input,
        };
        input
            .with_keyid(&self.keyid)
            .with_alg(ED25519.unwrap_or_default())
            .with_tag(TAG)
    }

    /// The signature base of `message`: the bytes the key signs.
    ///
    /// # Errors
    ///
    /// As [`Input::base`].
    pub fn base(&self, message: &Message<'_>) -> Result<Vec<u8>, BaseError> {
        message.base(&self.input())
    }

    /// The two fields `signature`, made over this, travels in under
    /// [`LABEL`].
    ///
    /// # Errors
    ///
    /// A parameter cannot be written in a structured field.
    pub fn fields(&self, signature: &[u8]) -> Result<[(String, String); 2], BaseError> {
        Ok(self
            .input()
            .fields(LABEL, signature)?
            .map(|(name, value)| (name.to_owned(), value)))
    }
}

/// Why a signature shown with a message is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The signature tagged as herald's is missing, unreadable or does not
    /// meet the demands.
    Refused(Refused),
    /// The signature names no key.
    Keyless,
    /// No signature base can be made of the message.
    Base(BaseError),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(Refused::Unsigned) => {
                write!(f, "the message carries no signature tagged {TAG}")
            }
            Self::Refused(refused) => refused.fmt(f),
            Self::Keyless => f.write_str("the signature names no key"),
            Self::Base(error) => error.fmt(f),
        }
    }
}

/// A signature tagged as herald's shown with a message: what it covers,
/// its bytes, and the base it must be the signature of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Presented {
    shown: message::Presented,
    base: Vec<u8>,
}

impl Presented {
    /// What it covers.
    #[must_use]
    pub const fn input(&self) -> &Input {
        self.shown.input()
    }

    /// The id of the key it names.
    #[must_use]
    pub fn keyid(&self) -> &str {
        self.input().keyid().unwrap_or_default()
    }

    /// Its bytes.
    #[must_use]
    pub fn signature(&self) -> &[u8] {
        self.shown.signature()
    }

    /// The signature base of the message it covers.
    #[must_use]
    pub fn base(&self) -> &[u8] {
        &self.base
    }

    /// Whether it meets `demands` at `now`.
    ///
    /// # Errors
    ///
    /// The first demand it fails.
    pub fn meets(&self, demands: &Demands<'_>, now: Timestamp) -> Result<(), Refusal> {
        self.shown.meets(demands, now).map_err(Refusal::Refused)
    }
}

/// What a receiver demands of a signature of herald's: that it covers
/// `components`, is by Ed25519, says when it was made and expires, carries
/// a nonce where it is `single_use`, lies within `skew` of now and lives no
/// longer than `longest`.
#[must_use]
pub const fn demands(
    components: &[Component],
    single_use: bool,
    skew: SignedDuration,
    longest: SignedDuration,
) -> Demands<'_> {
    Demands {
        components,
        alg: ED25519,
        nonce: single_use,
        created: true,
        expires: true,
        skew,
        longest: Some(longest),
    }
}

/// The signature tagged as herald's that `message` carries, with the base
/// it must be the signature of; each signature field is read only where it
/// holds at most `most` bytes.
///
/// # Errors
///
/// The message carries no such signature, its fields are too long or
/// cannot be read, it names no key, or no base can be made of the message.
pub fn presented(message: &Message<'_>, most: usize) -> Result<Presented, Refusal> {
    let headers = Headers::received(message.fields.iter().cloned());
    let shown =
        message::Presented::find(&headers, Pick::Tag(TAG), most).map_err(Refusal::Refused)?;
    if shown.input().keyid().is_none() {
        return Err(Refusal::Keyless);
    }
    let base = message.base(shown.input()).map_err(Refusal::Base)?;
    Ok(Presented { shown, base })
}

#[cfg(test)]
mod tests;
