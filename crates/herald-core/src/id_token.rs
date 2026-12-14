use std::collections::BTreeMap;
use std::fmt;

#[cfg(test)]
use base64::Engine as _;
use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;
use lunarlight_crypto::jws::Compact;
use lunarlight_crypto::{
    Algorithm, CryptoError, Jwk, JwkSet, PublicKey, Verifier, VerifyingKey, decode_base64url,
    encode_base64url,
};
use lunarlight_http::percent::{self, Kept};
use lunarlight_http::{Base, Plain};
use lunarlight_webhook::openid::Rules;
use lunarlight_webhook::{Refused, Timing};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::claim_pattern::ClaimPattern;
use crate::{KeptToken, digest};

/// What a request for an ID token names the audience it is meant for.
const AUDIENCE: &str = "audience";

/// What a CI's answer to a request for an ID token carries it under.
const ANSWERED: &str = "value";

/// What a key set herald writes lists the ids of its issuer's keys that are
/// not endorsed for what herald takes under.
const UNENDORSED: &str = "unendorsed";

/// The algorithm an ID token is signed with, of those herald checks.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
pub enum TokenAlgorithm {
    /// RSASSA-PKCS1-v1_5 with SHA-256.
    #[serde(rename = "RS256")]
    Rs256,
}

impl TokenAlgorithm {
    /// Every algorithm herald checks.
    pub const ALL: [Self; 1] = [Self::Rs256];

    /// Its name, as a token's header and the config write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rs256 => "RS256",
        }
    }

    /// The algorithm `name` names, of those herald checks.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|algorithm| algorithm.name() == name)
    }

    /// It, as Lunarlight names it.
    const fn lunarlight(self) -> Algorithm {
        match self {
            Self::Rs256 => Algorithm::RsaPkcs1Sha256,
        }
    }

    /// The algorithm Lunarlight names `algorithm`, of those herald checks.
    fn of(algorithm: Algorithm) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|ours| ours.lunarlight() == algorithm)
    }
}

/// Checks an ID token's signature by an issuer's RSA key, as herald's
/// verifier does.
pub trait Signatures: Sync {
    /// Whether `signature` is the signature of `message` under `algorithm`
    /// by the RSA key whose PKCS#1 `RSAPublicKey` is `key`.
    fn hold(
        &self,
        algorithm: TokenAlgorithm,
        key: &[u8],
        message: &[u8],
        signature: &[u8],
    ) -> impl Future<Output = bool> + Send;
}

/// [`Signatures`] as Lunarlight's rules ask a signature to be checked.
struct Through<'s, S>(&'s S);

impl<S: Signatures> Verifier for Through<'_, S> {
    fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        let public = match key {
            VerifyingKey::Public(public) => public.to_pkcs1(),
            VerifyingKey::Shared(_) => None,
        };
        async move {
            match (TokenAlgorithm::of(algorithm), public) {
                (Some(ours), Some(key)) => Ok(self.0.hold(ours, &key, message, signature).await),
                _ => Err(CryptoError::Unsupported { algorithm }),
            }
        }
    }
}

/// A clock that always answers one instant.
struct At(Timestamp);

impl Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// What an ID token is held to: Lunarlight's openid rules for a token of
/// one issuer meant for one audience, signed with an algorithm herald
/// checks by an RSA key of at least 2041 bits.
#[derive(Debug, Clone)]
pub struct TokenRules(Rules);

impl TokenRules {
    /// An `OpenID` Connect ID token of `issuer` meant for `audience`: it
    /// names whom it is about and when it was issued, is valid give or take
    /// `skew`, and lives no longer than `lifetime`.
    #[must_use]
    pub fn id_token(
        issuer: &str,
        audience: &str,
        (skew, lifetime): (SignedDuration, SignedDuration),
    ) -> Self {
        Self(
            Rules::new(issuer, audience)
                .algorithms(&TokenAlgorithm::ALL.map(TokenAlgorithm::lunarlight))
                .leeway(skew.unsigned_abs())
                .lifetime(lifetime.unsigned_abs()),
        )
    }

    /// A bearer token of `issuer` meant for `audience`, valid give or take
    /// `skew`, which need name neither whom it is about nor when it was
    /// issued.
    #[must_use]
    pub fn bearer(issuer: &str, audience: &str, skew: SignedDuration) -> Self {
        Self(
            Rules::jwt(issuer, audience)
                .algorithms(&TokenAlgorithm::ALL.map(TokenAlgorithm::lunarlight))
                .leeway(skew.unsigned_abs()),
        )
    }
}

/// An ID token read from its compact form, its signature not yet checked.
#[derive(Clone, PartialEq)]
pub struct IdToken {
    algorithm: String,
    key_id: Option<String>,
    claims: Map<String, Value>,
    signed: Vec<u8>,
    signature: Vec<u8>,
}

/// Why an ID token is not taken. None of them quotes the token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Untaken {
    /// It is not a compact JWS of a JSON header and JSON claims.
    Unreadable,
    /// It is signed with an algorithm its entry does not allow.
    Algorithm,
    /// No entry names its issuer.
    Issuer,
    /// It is not meant for this herald.
    Audience,
    /// One of its times does not hold, as this says: it expired, is not
    /// valid yet, names no expiry or issue, or lives too long.
    Time(&'static str),
    /// Its issuer's keys hold none it names.
    Key,
    /// The key it names is not one a signature is checked with, such as
    /// an RSA key shorter than 2041 bits.
    Unfit,
    /// Its signature does not hold.
    Signature,
    /// The claim of this name does not match its entry.
    Claim(String),
    /// Its issuer's keys could not be read: why.
    Keys(String),
    /// It was taken before, and each is taken once.
    Used,
    /// Whether it was taken before could not be read or kept: why.
    Unkept(String),
}

impl Untaken {
    /// Why a token names no expiry.
    pub const NO_EXPIRY: &str = "names no expiry";
    /// Why a token names no time it was issued.
    pub const NO_ISSUE: &str = "names no time it was issued";
    /// Why a token's time is not read.
    pub const UNWHOLE: &str = "names a time that is not a whole number of seconds since 1970";
    /// Why a token past its expiry is refused.
    pub const EXPIRED: &str = "has expired";
    /// Why a token before its `nbf` is refused.
    pub const EARLY: &str = "is not valid yet";
    /// Why a token issued later than now is refused.
    pub const AHEAD: &str = "was issued later than now";
    /// Why a token expiring before it was issued is refused.
    pub const BACKWARD: &str = "expires before it was issued";
    /// Why a token living longer than its entry allows is refused.
    pub const LONG: &str = "lives longer than its entry's lifetime allows";

    /// Whether herald cannot tell now whether the token holds, rather
    /// than knowing it does not.
    #[must_use]
    pub const fn unavailable(&self) -> bool {
        matches!(self, Self::Keys(_) | Self::Unkept(_))
    }

    /// Why a token Lunarlight's rules `refused` is not taken.
    fn refused(refused: &Refused) -> Self {
        match refused {
            Refused::WrongAudience => Self::Audience,
            Refused::WrongIssuer => Self::Issuer,
            Refused::Algorithm => Self::Algorithm,
            Refused::UnknownKey => Self::Key,
            Refused::UnusableKey | Refused::UnfitKey => Self::Unfit,
            Refused::WrongSignature => Self::Signature,
            Refused::OutsideTolerance { timing } => Self::Time(match timing {
                Timing::Expired => Self::EXPIRED,
                Timing::NotYet => Self::EARLY,
                Timing::IssuedAhead => Self::AHEAD,
                Timing::Backward => Self::BACKWARD,
                Timing::TooLong => Self::LONG,
                Timing::NoExpiry => Self::NO_EXPIRY,
                Timing::NoIssue => Self::NO_ISSUE,
                _ => Self::UNWHOLE,
            }),
            _ => Self::Unreadable,
        }
    }
}

impl fmt::Display for Untaken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable => f.write_str("the ID token cannot be read"),
            Self::Algorithm => f.write_str(
                "the ID token is signed with an algorithm its issuer's entry does not allow",
            ),
            Self::Issuer => f.write_str("no app takes ID tokens of the token's issuer"),
            Self::Audience => f.write_str("the ID token is not meant for this herald"),
            Self::Time(why) => write!(f, "the ID token {why}"),
            Self::Key => f.write_str("the ID token's issuer publishes no key it names"),
            Self::Unfit => {
                f.write_str("the key the ID token names is not one a signature is checked with")
            }
            Self::Signature => f.write_str("the ID token's signature does not hold"),
            Self::Claim(name) => write!(
                f,
                "the ID token's claim {name} does not match its app's entry"
            ),
            Self::Keys(why) => write!(f, "the token's issuer's keys could not be read: {why}"),
            Self::Used => f.write_str("the ID token was taken before, and each is taken once"),
            Self::Unkept(why) => write!(
                f,
                "whether the ID token was taken before could not be kept: {why}"
            ),
        }
    }
}

impl fmt::Debug for IdToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IdToken")
            .field("algorithm", &self.algorithm)
            .field("key_id", &self.key_id)
            .field("issuer", &self.issuer())
            .finish_non_exhaustive()
    }
}

impl IdToken {
    /// The claim naming the token's issuer.
    pub const ISSUER: &str = "iss";

    /// The most bytes an ID token is read from.
    pub const MOST: usize = 16 * 1024;

    /// The claims a token's evidence keeps wherever the token carries
    /// them, beside those its entry binds: its id, its subject, the commit,
    /// and the run, job and workflow GitHub Actions and GitLab CI name.
    pub const EVIDENCED: [&str; 9] = [
        "jti",
        "sub",
        "sha",
        "run_id",
        "run_attempt",
        "job_workflow_ref",
        "pipeline_id",
        "job_id",
        "ci_config_ref_uri",
    ];

    /// What follows the address `url` a CI takes requests for ID tokens
    /// at, so it is asked for one meant for `audience`: the audience as
    /// the query's next part, or as the query where it has none, each byte
    /// but RFC 3986's unreserved ones percent-encoded, as Lunarlight's
    /// request for GitHub Actions' token writes it.
    #[must_use]
    pub fn asking(url: &str, audience: &str) -> String {
        let joined = if url.contains('?') { '&' } else { '?' };
        let audience = percent::encode(audience.as_bytes(), Kept::UNRESERVED);
        format!("{joined}{AUDIENCE}={audience}")
    }

    /// Whether `url` is an address a CI may be asked for an ID token at,
    /// as Lunarlight reads an endpoint a token is sent to: `https`, or
    /// plain `http` to this machine alone, as a runner on it serves.
    #[must_use]
    pub fn askable(url: &str) -> bool {
        Base::endpoint(url, Plain::Loopback).is_ok()
    }

    /// The token a CI's answer `body` to a request for one carries under
    /// `value`, as GitHub Actions answers.
    #[must_use]
    pub fn answered(body: &[u8]) -> Option<String> {
        match serde_json::from_slice::<Value>(body).ok()?.get(ANSWERED)? {
            Value::String(token) => Some(token.clone()),
            _ => None,
        }
    }

    /// Whether `text` is shaped as a compact JWS: three parts, two dots.
    #[must_use]
    pub fn shaped(text: &str) -> bool {
        text.bytes().filter(|&byte| byte == b'.').count() == 2
    }

    /// The token `text` writes.
    ///
    /// # Errors
    ///
    /// Where it is longer than [`Self::MOST`], is not three base64url parts,
    /// or its header or claims are not JSON objects, or its header names no
    /// algorithm.
    pub fn read(text: &str) -> Result<Self, Untaken> {
        let token = Compact::read_within(text, Self::MOST).map_err(|_| Untaken::Unreadable)?;
        let claims = token.unverified_claims().map_err(|_| Untaken::Unreadable)?;
        let algorithm = token.member("alg").ok_or(Untaken::Unreadable)?;
        Ok(Self {
            algorithm: algorithm.to_owned(),
            key_id: token.key_id().map(str::to_owned),
            claims,
            signed: token.signing_input().as_bytes().to_vec(),
            signature: token.signature().to_vec(),
        })
    }

    /// Its issuer, where it names one.
    #[must_use]
    pub fn issuer(&self) -> Option<&str> {
        self.claims.get(Self::ISSUER).and_then(Value::as_str)
    }

    /// What it is remembered by once taken: its issuer's digest, and the
    /// digest of its `jti`, or where it names none, of its signed bytes and
    /// signature; so no part of it is kept, and no other encoding of it
    /// is remembered apart.
    #[must_use]
    pub fn remembered_as(&self) -> String {
        let used = match self.claims.get("jti").and_then(Value::as_str) {
            Some(id) => digest(&format!("jti\n{id}")),
            None => digest(&format!(
                "token\n{}\n{}",
                String::from_utf8_lossy(&self.signed),
                encode_base64url(&self.signature)
            )),
        };
        format!("{}/{used}", digest(self.issuer().unwrap_or_default()))
    }

    /// The key it names, where it names one.
    #[must_use]
    pub fn key_id(&self) -> Option<&str> {
        self.key_id.as_deref()
    }

    /// The bytes its signature is over.
    #[must_use]
    pub fn signed(&self) -> &[u8] {
        &self.signed
    }

    /// Its signature.
    #[must_use]
    pub fn signature(&self) -> &[u8] {
        &self.signature
    }

    /// The algorithm it is signed with, where it is one of `allowed`.
    ///
    /// # Errors
    ///
    /// Where its header names any other.
    pub fn algorithm(&self, allowed: &[TokenAlgorithm]) -> Result<TokenAlgorithm, Untaken> {
        TokenAlgorithm::named(&self.algorithm)
            .filter(|algorithm| allowed.contains(algorithm))
            .ok_or(Untaken::Algorithm)
    }

    /// Whether it is meant for `audience`, whatever its times, as
    /// Lunarlight's rules for a JWT of its own issuer read it: its `aud`
    /// names the audience and no other, more than once only with an
    /// `azp`, and any `azp` it names is the audience.
    #[must_use]
    pub fn meant_for(&self, audience: &str) -> bool {
        let own = TokenRules::bearer(
            self.issuer().unwrap_or_default(),
            audience,
            SignedDuration::ZERO,
        );
        matches!(
            self.screened(&own, Timestamp::UNIX_EPOCH),
            Ok(()) | Err(Untaken::Time(_))
        )
    }

    /// Whether it is meant for `audience` and valid at `now`, give or take
    /// `skew`, living no longer than `lifetime`, as [`TokenRules::id_token`]
    /// holds a token of its own issuer before its signature is checked:
    /// its `aud` names the audience and no other, more than once only with
    /// an `azp`, any `azp` it names is the audience, it is signed with an
    /// algorithm herald checks and names no critical header member, its
    /// `exp` is still ahead, its `iat` and any `nbf` are not ahead, each a
    /// whole number of seconds by value, and from `iat` to `exp` is no
    /// longer than `lifetime`.
    ///
    /// # Errors
    ///
    /// Where it names another audience, no issuer, another algorithm, no
    /// expiry or issue, a time that is not whole seconds, a time outside
    /// them, or a longer life, and where its header cannot be read.
    pub fn held_to(
        &self,
        audience: &str,
        now: Timestamp,
        bounds: (SignedDuration, SignedDuration),
    ) -> Result<(), Untaken> {
        let own = TokenRules::id_token(self.issuer().unwrap_or_default(), audience, bounds);
        self.screened(&own, now)
    }

    /// Whether `rules` hold it at `now` before its signature is
    /// checked: its form, its algorithm, its issuer, its audience and its
    /// times.
    ///
    /// # Errors
    ///
    /// Why `rules` do not hold it.
    pub fn screened(&self, rules: &TokenRules, now: Timestamp) -> Result<(), Untaken> {
        rules
            .0
            .screen(&self.written(), &At(now))
            .map(drop)
            .map_err(|refused| Untaken::refused(&refused))
    }

    /// When it was issued, where it says, and when it expires, where
    /// `key` signed it, as `signatures` checks the signature, and
    /// `rules` hold all of it at `now`.
    ///
    /// # Errors
    ///
    /// Why `rules` do not hold it, its key is not one a signature is
    /// checked with, or its signature does not hold.
    pub async fn checked(
        &self,
        rules: &TokenRules,
        key: &RsaKey,
        signatures: &impl Signatures,
        now: Timestamp,
    ) -> Result<(Option<Timestamp>, Timestamp), Untaken> {
        let jwk = PublicKey::rsa(&key.modulus, &key.exponent)
            .ok()
            .and_then(Jwk::public_of)
            .map(|jwk| match &key.id {
                Some(id) => jwk.with_id(id),
                None => jwk,
            });
        let unusable = jwk.is_none() && key.id.is_some() && key.id.as_deref() == self.key_id();
        let checked = rules
            .0
            .check(
                &Through(signatures),
                &self.written(),
                &JwkSet::of(jwk),
                &At(now),
            )
            .await
            .map_err(|refused| match Untaken::refused(&refused) {
                Untaken::Key if unusable => Untaken::Unfit,
                untaken => untaken,
            })?;
        let at = |name: &str| {
            checked
                .claim(name)
                .and_then(|seconds| seconds.parse().ok())
                .and_then(|seconds| Timestamp::from_second(seconds).ok())
        };
        Ok((
            at("iat"),
            at("exp").ok_or(Untaken::Time(Untaken::NO_EXPIRY))?,
        ))
    }

    /// Its compact form, as it was read.
    fn written(&self) -> String {
        format!(
            "{}.{}",
            String::from_utf8_lossy(&self.signed),
            encode_base64url(&self.signature)
        )
    }

    /// The claim `name`, written as text: a string as it is, a number or a
    /// flag as JSON writes it, and nothing for any other value.
    #[must_use]
    pub fn claim(&self, name: &str) -> Option<String> {
        match self.claims.get(name)? {
            Value::String(text) => Some(text.clone()),
            Value::Number(number) => Some(number.to_string()),
            Value::Bool(flag) => Some(flag.to_string()),
            _ => None,
        }
    }

    /// Whether every claim `wanted` names matches its pattern.
    ///
    /// # Errors
    ///
    /// The first claim, by name, that is absent or does not match.
    pub fn matching(&self, wanted: &BTreeMap<String, ClaimPattern>) -> Result<(), Untaken> {
        match wanted.iter().find(|(name, pattern)| {
            self.claim(name)
                .is_none_or(|claim| !pattern.matches(&claim))
        }) {
            Some((name, _)) => Err(Untaken::Claim(name.clone())),
            None => Ok(()),
        }
    }

    /// What it says of the run it was issued to, as evidence: its issuer,
    /// each claim of [`Self::EVIDENCED`] it carries and each claim `bound`
    /// names, written as text; the token itself never.
    #[must_use]
    pub fn evidence(&self, bound: &BTreeMap<String, ClaimPattern>) -> BTreeMap<String, String> {
        std::iter::once(Self::ISSUER)
            .chain(Self::EVIDENCED)
            .chain(bound.keys().map(String::as_str))
            .filter_map(|name| Some((name.to_owned(), self.claim(name)?)))
            .collect()
    }
}

/// The RSA keys an issuer publishes for its tokens, each by the id it gives
/// it, and the ids of those it publishes that are not endorsed for what
/// herald takes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeySet {
    keys: Vec<RsaKey>,
    unendorsed: Vec<String>,
}

/// One RSA public key of an issuer's key set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RsaKey {
    /// The id the issuer gives it.
    pub id: Option<String>,
    /// Its modulus, big-endian.
    pub modulus: Vec<u8>,
    /// Its public exponent, big-endian.
    pub exponent: Vec<u8>,
    /// What its issuer endorses it for, such as the Bot Framework's
    /// channels.
    pub endorsements: Vec<String>,
}

impl KeySet {
    /// The most keys a key set may list.
    pub const MOST: usize = 1024;

    /// The RSA signing keys of the JSON Web Key Set `body`, skipping every
    /// key of another type, use or algorithm, each with what it is
    /// endorsed for.
    ///
    /// # Errors
    ///
    /// Where the body is not a JSON object holding a `keys` array, or the
    /// array lists more than [`Self::MOST`] keys.
    pub fn read(body: &[u8]) -> Result<Self, Untaken> {
        let unread = || Untaken::Keys("the key set is not a JSON Web Key Set".to_owned());
        let Ok(Value::Object(set)) = serde_json::from_slice::<Value>(body) else {
            return Err(unread());
        };
        let Some(Value::Array(listed)) = set.get("keys") else {
            return Err(unread());
        };
        if listed.len() > Self::MOST {
            return Err(Untaken::Keys(format!(
                "the key set lists more than {} keys",
                Self::MOST
            )));
        }
        let text = |key: &Map<String, Value>, name: &str| {
            key.get(name).and_then(Value::as_str).map(str::to_owned)
        };
        let texts = |value: Option<&Value>| -> Vec<String> {
            value
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        };
        let keys = listed
            .iter()
            .filter_map(Value::as_object)
            .filter(|key| text(key, "kty").as_deref() == Some("RSA"))
            .filter(|key| text(key, "use").is_none_or(|used| used == "sig"))
            .filter(|key| {
                text(key, "alg").is_none_or(|algorithm| algorithm == TokenAlgorithm::Rs256.name())
            })
            .filter_map(|key| {
                Some(RsaKey {
                    id: text(key, "kid"),
                    modulus: decoded(&text(key, "n")?)?,
                    exponent: decoded(&text(key, "e")?)?,
                    endorsements: texts(key.get("endorsements")),
                })
            })
            .collect();
        Ok(Self {
            keys,
            unendorsed: texts(set.get(UNENDORSED)),
        })
    }

    /// Its keys endorsed for `endorsement`, each kept without what it is
    /// endorsed for, and the ids of the rest.
    #[must_use]
    pub fn endorsed(&self, endorsement: &str) -> Self {
        let (endorsed, rest): (Vec<&RsaKey>, Vec<&RsaKey>) = self.keys.iter().partition(|key| {
            key.endorsements
                .iter()
                .any(|endorsed| endorsed == endorsement)
        });
        Self {
            keys: endorsed
                .into_iter()
                .map(|key| RsaKey {
                    endorsements: Vec::new(),
                    ..key.clone()
                })
                .collect(),
            unendorsed: rest.into_iter().filter_map(|key| key.id.clone()).collect(),
        }
    }

    /// Whether `id` names a key its issuer publishes that is not endorsed
    /// for what herald takes.
    #[must_use]
    pub fn unendorsed(&self, id: Option<&str>) -> bool {
        id.is_some_and(|id| self.unendorsed.iter().any(|named| named == id))
    }

    /// It written as a JSON Web Key Set, as [`Self::read`] reads it back.
    #[must_use]
    pub fn written(&self) -> Vec<u8> {
        let keys: Vec<Value> = self
            .keys
            .iter()
            .map(|key| {
                let mut written = Map::new();
                written.insert("kty".to_owned(), Value::from("RSA"));
                if let Some(id) = &key.id {
                    written.insert("kid".to_owned(), Value::from(id.as_str()));
                }
                written.insert("n".to_owned(), Value::from(encode_base64url(&key.modulus)));
                written.insert("e".to_owned(), Value::from(encode_base64url(&key.exponent)));
                if !key.endorsements.is_empty() {
                    written.insert(
                        "endorsements".to_owned(),
                        Value::from(key.endorsements.clone()),
                    );
                }
                Value::Object(written)
            })
            .collect();
        let mut set = Map::new();
        set.insert("keys".to_owned(), Value::Array(keys));
        if !self.unendorsed.is_empty() {
            set.insert(UNENDORSED.to_owned(), Value::from(self.unendorsed.clone()));
        }
        serde_json::to_vec(&Value::Object(set)).unwrap_or_default()
    }

    /// The key `id` names; with no id, its only key.
    #[must_use]
    pub fn key(&self, id: Option<&str>) -> Option<&RsaKey> {
        match id {
            Some(id) => self.keys.iter().find(|key| key.id.as_deref() == Some(id)),
            None => match self.keys.as_slice() {
                [only] => Some(only),
                _ => None,
            },
        }
    }

    /// Whether it holds no key.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

/// An issuer's key set as the store keeps it: as read and when, and when
/// it was last fetched or tried, so it is fetched at most once in a
/// cooldown whatever tokens name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeptKeys {
    keys: Value,
    /// When the keys were read; none where none ever was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fetched: Option<Timestamp>,
    /// When they were last fetched, or tried.
    pub tried: Timestamp,
}

impl KeptKeys {
    /// The key set `body`, read at `now`.
    #[must_use]
    pub fn new(body: &[u8], now: Timestamp) -> Self {
        Self {
            keys: serde_json::from_slice(body).unwrap_or_default(),
            fetched: Some(now),
            tried: now,
        }
    }

    /// No key set, tried at `now`.
    #[must_use]
    pub const fn untried(now: Timestamp) -> Self {
        Self {
            keys: Value::Null,
            fetched: None,
            tried: now,
        }
    }

    /// It, tried again at `now` and kept as it was.
    #[must_use]
    pub fn tried_at(self, now: Timestamp) -> Self {
        Self { tried: now, ..self }
    }

    /// Its keys; none where they do not read.
    #[must_use]
    pub fn keys(&self) -> KeySet {
        serde_json::to_vec(&self.keys)
            .ok()
            .and_then(|body| KeySet::read(&body).ok())
            .unwrap_or_default()
    }

    /// The key set `token` keeps, where it reads.
    #[must_use]
    pub fn read(token: &KeptToken) -> Option<Self> {
        serde_json::from_slice(&token.sealed_bytes()?).ok()
    }

    /// It as the record `name`, its keys used until `expires`.
    #[must_use]
    pub fn kept(&self, name: String, expires: Timestamp) -> KeptToken {
        KeptToken::new(name, &serde_json::to_vec(self).unwrap_or_default(), expires)
    }
}

/// The key set address the discovery document `body` of an issuer names,
/// where the document is the issuer's own and the address is `https` on the
/// issuer's origin.
///
/// # Errors
///
/// Where the body names another issuer, no `jwks_uri`, or one elsewhere.
pub fn jwks_uri(body: &[u8], issuer: &str) -> Result<String, Untaken> {
    jwks_uri_on(body, issuer, issuer)
}

/// The key set address the discovery document `body` of `issuer` names,
/// where the document is that issuer's and the address is `https` on the
/// origin of `on`, the document's own address where it is not on the
/// issuer's origin.
///
/// # Errors
///
/// Where the body names another issuer, no `jwks_uri`, or one elsewhere.
pub fn jwks_uri_on(body: &[u8], issuer: &str, on: &str) -> Result<String, Untaken> {
    let refused = |why: &str| Untaken::Keys(why.to_owned());
    let Ok(Value::Object(document)) = serde_json::from_slice::<Value>(body) else {
        return Err(refused("the discovery document is not a JSON object"));
    };
    if document.get("issuer").and_then(Value::as_str) != Some(issuer) {
        return Err(refused("the discovery document names another issuer"));
    }
    let named = document
        .get("jwks_uri")
        .and_then(Value::as_str)
        .ok_or_else(|| refused("the discovery document names no jwks_uri"))?;
    if !same_origin(named, on) {
        return Err(refused(
            "the discovery document's jwks_uri is not https on the issuer's own origin",
        ));
    }
    Ok(named.to_owned())
}

/// Whether the discovery document `body` lists `algorithm` among those its
/// issuer signs ID tokens with.
#[must_use]
pub fn signs_with(body: &[u8], algorithm: TokenAlgorithm) -> bool {
    serde_json::from_slice::<Value>(body)
        .ok()
        .as_ref()
        .and_then(|document| document.get("id_token_signing_alg_values_supported"))
        .and_then(Value::as_array)
        .is_some_and(|listed| {
            listed
                .iter()
                .any(|named| named.as_str() == Some(algorithm.name()))
        })
}

/// Where an issuer publishes its discovery document.
#[must_use]
pub fn discovery_of(issuer: &str) -> String {
    format!(
        "{}/.well-known/openid-configuration",
        issuer.trim_end_matches('/')
    )
}

/// Whether `url` is `https` on the origin of `issuer`.
#[must_use]
pub fn same_origin(url: &str, issuer: &str) -> bool {
    match (url::Url::parse(url), url::Url::parse(issuer)) {
        (Ok(url), Ok(issuer)) => {
            url.scheme() == "https"
                && url.origin() == issuer.origin()
                && url.username().is_empty()
                && url.password().is_none()
        }
        _ => false,
    }
}

fn decoded(part: &str) -> Option<Vec<u8>> {
    decode_base64url(part)
}

#[cfg(test)]
mod tests;
