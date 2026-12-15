use jiff::Timestamp;
use lunarlight_aws::{Credentials, Signer, Unkeyed};
#[cfg(test)]
use lunarlight_crypto::encode_hex;
use lunarlight_http::Request;
use lunarlight_secret::{STAND_IN, Secret, SecretText};

/// What a request is signed with, and for which service where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signing<'a> {
    /// The access key's id.
    pub access_key_id: &'a Secret<String>,
    /// The secret access key.
    pub secret_access_key: &'a Secret<String>,
    /// A session token, where the credentials are temporary.
    pub session_token: Option<&'a Secret<String>>,
    /// The region, such as `eu-west-1`.
    pub region: &'a str,
    /// The service, as AWS names it in a signature's scope, such as
    /// `dynamodb` or `lambda`.
    pub service: &'a str,
}

#[cfg(test)]
fn hmac(key: &[u8], message: &[u8]) -> Vec<u8> {
    use hmac::{Hmac, KeyInit, Mac};
    <Hmac<sha2::Sha256> as KeyInit>::new_from_slice(key)
        .map(|mut mac| {
            mac.update(message);
            mac.finalize().into_bytes().to_vec()
        })
        .unwrap_or_default()
}

/// The key a day's requests to `service` in `region` are signed with,
/// derived from `secret`.
#[cfg(test)]
#[must_use]
pub(crate) fn signing_key(secret: &str, day: &str, region: &str, service: &str) -> Vec<u8> {
    let dated = hmac(format!("AWS4{secret}").as_bytes(), day.as_bytes());
    let regional = hmac(&dated, region.as_bytes());
    let serviced = hmac(&regional, service.as_bytes());
    hmac(&serviced, b"aws4_request")
}

/// The header a signed request carries its signature in.
const AUTHORIZATION: &str = "Authorization";

/// The header a signed request carries its session token in.
const TOKEN: &str = "X-Amz-Security-Token";

/// What `Authorization` holds before the key's id.
const CREDENTIAL: &str = "Credential=";

/// Why a request is not signed, so that it is not sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unsigned {
    /// The secret of this name is empty where another credential is not,
    /// so the request is no preview either.
    Empty(String),
    /// The secret of this name holds a character the header it is written
    /// into cannot carry.
    Uncarried(String),
    /// The signer refused, for this reason.
    Refused(String),
}

impl std::fmt::Display for Unsigned {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty(name) => write!(
                f,
                "the secret {name} is empty, so no request is signed with it"
            ),
            Self::Uncarried(name) => write!(
                f,
                "the secret {name} holds a character no header can carry, so no request is signed with it"
            ),
            Self::Refused(why) => write!(f, "the request could not be signed: {why}"),
        }
    }
}

/// `secret`, where it holds something.
///
/// # Errors
///
/// [`Unsigned::Empty`] where it is empty.
fn filled(secret: &Secret<String>) -> Result<Secret<String>, Unsigned> {
    if secret.expose().is_empty() {
        return Err(Unsigned::Empty(
            secret.name().unwrap_or_default().to_owned(),
        ));
    }
    Ok(secret.clone())
}

/// `secret` as a header carries it.
///
/// # Errors
///
/// [`Unsigned::Empty`] where it is empty, and [`Unsigned::Uncarried`] where
/// it holds what no header carries.
fn carried(secret: &Secret<String>) -> Result<Secret<String>, Unsigned> {
    filled(secret)?;
    lunarlight_http::Credential::new(secret.clone())
        .map(|_| secret.clone())
        .map_err(|_| Unsigned::Uncarried(secret.name().unwrap_or_default().to_owned()))
}

/// Whether `signing` holds [`STAND_IN`] in every credential, as a preview
/// holds each secret.
fn previewed(signing: &Signing<'_>) -> bool {
    [
        Some(signing.access_key_id),
        Some(signing.secret_access_key),
        signing.session_token,
    ]
    .into_iter()
    .flatten()
    .all(|secret| secret.expose().as_str() == STAND_IN)
}

/// `request` with the headers Lunarlight's unkeyed signer writes at `now`
/// for `signing`'s region and service, the key's id and the session token
/// written as secrets where it leaves them empty, and the signature empty.
fn preview(request: Request, signing: &Signing<'_>, now: Timestamp) -> Result<Request, Unsigned> {
    let unkeyed = Unkeyed::new(signing.region, signing.service).map_err(refused)?;
    let unkeyed = match signing.session_token {
        Some(_) => unkeyed.with_session_token(),
        None => unkeyed,
    };
    let preview = unkeyed.preview(&request, now).map_err(refused)?;
    let written: Vec<&(String, String)> = preview
        .headers()
        .iter()
        .filter(|(name, _)| request.headers.get(name).is_none())
        .collect();
    Ok(written.into_iter().fold(request, |request, (name, value)| {
        let value = match (name.as_str(), signing.session_token) {
            (AUTHORIZATION, _) => credited(value, signing.access_key_id),
            (TOKEN, Some(token)) => SecretText::plain("").and_secret(token.clone()),
            _ => SecretText::plain(value),
        };
        request.replacing(name, value)
    }))
}

/// The `Authorization` an unkeyed signer wrote, `written`, with `id` as the
/// key's id it left empty.
fn credited(written: &str, id: &Secret<String>) -> SecretText {
    let (before, after) = written.split_once(CREDENTIAL).unwrap_or((written, ""));
    SecretText::plain(format!("{before}{CREDENTIAL}"))
        .and_secret(id.clone())
        .and(after)
}

fn refused(refused: lunarlight_aws::Error) -> Unsigned {
    Unsigned::Refused(refused.to_string())
}

/// `request`, its body of the media type `kind` where it has one, with the
/// `x-amz-` headers `amz`, signed at `now` with AWS Signature Version 4 by
/// Lunarlight's signer under the rules every service but S3 reads. A
/// request whose credentials all hold [`STAND_IN`], as a preview holds each
/// secret, is written with its signature empty, as Lunarlight's unkeyed
/// signer writes it.
///
/// # Errors
///
/// [`Unsigned`] where the request cannot be signed, so that it is never
/// sent unsigned: a credential empty where another is not, a key id or a
/// session token no header can carry, or a refusal of the signer's.
pub fn signed(
    request: Request,
    kind: Option<&str>,
    amz: &[(&str, &str)],
    signing: &Signing<'_>,
    now: Timestamp,
) -> Result<Request, Unsigned> {
    let mut request = match kind {
        Some(kind) => request.header("Content-Type", SecretText::plain(kind)),
        None => request,
    };
    for (name, value) in amz {
        request = request.header(format!("X-Amz-{name}"), SecretText::plain(*value));
    }
    if previewed(signing) {
        return preview(request, signing, now);
    }
    let mut keys = Credentials::new(
        carried(signing.access_key_id)?,
        filled(signing.secret_access_key)?,
    );
    if let Some(token) = signing.session_token {
        keys = keys.with_session_token(carried(token)?);
    }
    Signer::new(keys, signing.region, signing.service)
        .and_then(|signer| signer.sign(request, now))
        .map_err(refused)
}

#[cfg(test)]
mod tests {
    use lunarlight_http::Method;

    use super::*;

    #[test]
    fn the_signing_key_is_the_one_aws_documents() {
        assert_eq!(
            encode_hex(&signing_key(
                include_str!("../fixtures/aws-documented-secret.test.txt").trim(),
                "20120215",
                "us-east-1",
                "iam"
            )),
            "f4780e2d9f65fa895f9c67b32ce1baf0b0d8a43505a000a1a9e090d414db404d"
        );
    }

    fn header(request: &Request, name: &str) -> String {
        request
            .headers
            .iter()
            .find(|(header, _)| header == name)
            .map(|(_, value)| value.expose().to_string())
            .unwrap_or_default()
    }

    #[test]
    fn a_request_carries_the_signature_aws_s_own_test_suite_gives() {
        let id = Secret::named("AWS_ACCESS_KEY_ID", "AKIDEXAMPLE");
        let key = Secret::named(
            "AWS_SECRET_ACCESS_KEY",
            include_str!("../fixtures/aws-documented-secret.test.txt").trim(),
        );
        let request = Request::new(
            Method::Post,
            SecretText::plain("https://example.amazonaws.com/"),
        )
        .body(b"Param1=value1".to_vec());
        let signing = Signing {
            access_key_id: &id,
            secret_access_key: &key,
            session_token: None,
            region: "us-east-1",
            service: "service",
        };
        let signed = signed(
            request,
            Some("application/x-www-form-urlencoded"),
            &[],
            &signing,
            "2015-08-30T12:36:00Z".parse().unwrap(),
        )
        .unwrap();
        assert_eq!(
            header(&signed, "Authorization"),
            "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/service/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=ff11897932ad3f4e8b18135d722051e5ac45fc38421b1da7b9d196a0fe09473a"
        );
    }

    #[test]
    fn a_request_with_no_body_is_signed_under_its_own_method_without_a_media_type() {
        let id = Secret::named("AWS_ACCESS_KEY_ID", "id");
        let key = Secret::named("AWS_SECRET_ACCESS_KEY", "k".repeat(40));
        let signing = Signing {
            access_key_id: &id,
            secret_access_key: &key,
            session_token: None,
            region: "eu-west-1",
            service: "ses",
        };
        let now: Timestamp = "2026-11-28T12:00:00Z".parse().unwrap();
        let url = "https://email.eu-west-1.amazonaws.com/v2/email/account";
        let read = |method| {
            signed(
                Request::new(method, SecretText::plain(url)),
                None,
                &[],
                &signing,
                now,
            )
            .unwrap()
        };
        let got = read(Method::Get);
        assert_eq!(header(&got, "Content-Type"), "");
        let authorization = header(&got, "Authorization");
        assert!(
            authorization.starts_with("AWS4-HMAC-SHA256 Credential=id/20261128/eu-west-1/ses/aws4_request, SignedHeaders=host;x-amz-date, Signature="),
            "{authorization}"
        );
        assert_ne!(header(&read(Method::Post), "Authorization"), authorization);
    }

    #[test]
    fn a_request_whose_credentials_all_hold_the_stand_in_as_a_preview_holds_them_is_signed_with_nothing()
     {
        let now: Timestamp = "2026-11-28T12:00:00Z".parse().unwrap();
        let url = "https://email.eu-west-1.amazonaws.com/v2/email/account";
        let read = |id: &Secret<String>,
                    key: &Secret<String>,
                    token: Option<&Secret<String>>,
                    region: &str| {
            let signing = Signing {
                access_key_id: id,
                secret_access_key: key,
                session_token: token,
                region,
                service: "ses",
            };
            signed(
                Request::new(Method::Get, SecretText::plain(url)),
                None,
                &[],
                &signing,
                now,
            )
            .map(|got| {
                (
                    header(&got, "Authorization"),
                    header(&got, "X-Amz-Security-Token"),
                )
            })
        };
        let standing_id = Secret::named("AWS_ACCESS_KEY_ID", STAND_IN);
        let standing_key = Secret::named("AWS_SECRET_ACCESS_KEY", STAND_IN);
        let standing_token = Secret::named("AWS_SESSION_TOKEN", STAND_IN);
        assert_eq!(
            read(&standing_id, &standing_key, None, "eu-west-1"),
            Ok((
                format!(
                    "AWS4-HMAC-SHA256 Credential={STAND_IN}/20261128/eu-west-1/ses/aws4_request, SignedHeaders=host;x-amz-date, Signature="
                ),
                String::new()
            ))
        );
        assert_eq!(
            read(
                &standing_id,
                &standing_key,
                Some(&standing_token),
                "eu-west-1"
            ),
            Ok((
                format!(
                    "AWS4-HMAC-SHA256 Credential={STAND_IN}/20261128/eu-west-1/ses/aws4_request, SignedHeaders=host;x-amz-date;x-amz-security-token, Signature="
                ),
                STAND_IN.to_owned()
            ))
        );
        assert!(matches!(
            read(&standing_id, &standing_key, None, "eu west"),
            Err(Unsigned::Refused(_))
        ));
        let id = Secret::named("AWS_ACCESS_KEY_ID", "id");
        let key = Secret::named("AWS_SECRET_ACCESS_KEY", "k".repeat(40));
        let token = Secret::named("AWS_SESSION_TOKEN", "session");
        let empty_id = Secret::named("AWS_ACCESS_KEY_ID", "");
        let empty_key = Secret::named("AWS_SECRET_ACCESS_KEY", "");
        let empty_token = Secret::named("AWS_SESSION_TOKEN", "");
        for (id, key, token, empty) in [
            (&empty_id, &key, None, "AWS_ACCESS_KEY_ID"),
            (&id, &empty_key, None, "AWS_SECRET_ACCESS_KEY"),
            (&id, &key, Some(&empty_token), "AWS_SESSION_TOKEN"),
            (&empty_id, &empty_key, Some(&token), "AWS_ACCESS_KEY_ID"),
            (&empty_id, &empty_key, None, "AWS_ACCESS_KEY_ID"),
        ] {
            let refused = read(id, key, token, "eu-west-1").unwrap_err();
            assert_eq!(refused, Unsigned::Empty(empty.to_owned()));
            assert_eq!(
                refused.to_string(),
                format!("the secret {empty} is empty, so no request is signed with it")
            );
        }
    }

    #[test]
    fn a_request_is_signed_over_its_headers_and_body_with_its_token_where_it_has_one() {
        let id = Secret::named("AWS_ACCESS_KEY_ID", "AKIDEXAMPLE");
        let key = Secret::named(
            "AWS_SECRET_ACCESS_KEY",
            "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY",
        );
        let token = Secret::named("AWS_SESSION_TOKEN", "session");
        let now: Timestamp = "2026-11-05T23:00:00Z".parse().unwrap();
        let request = || {
            Request::new(
                Method::Post,
                SecretText::plain("https://dynamodb.eu-west-1.amazonaws.com/"),
            )
            .body(br#"{"TableName":"herald"}"#.to_vec())
        };
        let mut signing = Signing {
            access_key_id: &id,
            secret_access_key: &key,
            session_token: None,
            region: "eu-west-1",
            service: "dynamodb",
        };
        let json = Some("application/x-amz-json-1.0");
        let target = [("Target", "DynamoDB_20120810.GetItem")];
        let plain = signed(request(), json, &target, &signing, now).unwrap();
        assert_eq!(header(&plain, "X-Amz-Date"), "20261105T230000Z");
        assert_eq!(header(&plain, "X-Amz-Target"), "DynamoDB_20120810.GetItem");
        let authorization = header(&plain, "Authorization");
        assert_eq!(
            authorization,
            "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20261105/eu-west-1/dynamodb/aws4_request, SignedHeaders=content-type;host;x-amz-date;x-amz-target, Signature=815c67390ae7dfcff4ba13a9df909f854e22dc65cb561ed53256a9a8aec02658"
        );
        assert_eq!(header(&plain, "X-Amz-Security-Token"), "");
        signing.session_token = Some(&token);
        let tokened = signed(request(), json, &target, &signing, now).unwrap();
        assert_eq!(header(&tokened, "X-Amz-Security-Token"), "session");
        let authorization = header(&tokened, "Authorization");
        assert!(
            authorization.contains(
                "SignedHeaders=content-type;host;x-amz-date;x-amz-security-token;x-amz-target"
            ),
            "{authorization}"
        );
        assert!(!format!("{tokened:?}").contains("AKIDEXAMPLE"));
        let other = signed(request().body(b"{}".to_vec()), json, &target, &signing, now).unwrap();
        assert_ne!(header(&other, "Authorization"), authorization);
        let invoked = signed(
            Request::new(
                Method::Post,
                SecretText::plain(
                    "https://lambda.eu-west-1.amazonaws.com/2015-03-31/functions/herald/invocations",
                ),
            ),
            Some("application/json"),
            &[("Invocation-Type", "Event")],
            &Signing {
                service: "lambda",
                ..signing
            },
            now,
        )
        .unwrap();
        assert_eq!(header(&invoked, "X-Amz-Invocation-Type"), "Event");
        let authorization = header(&invoked, "Authorization");
        assert!(
            authorization.contains("/lambda/aws4_request, SignedHeaders=content-type;host;x-amz-date;x-amz-invocation-type;x-amz-security-token, "),
            "{authorization}"
        );
    }

    #[test]
    fn each_method_is_signed_under_its_own_name() {
        let id = Secret::named("AWS_ACCESS_KEY_ID", "id");
        let key = Secret::named("AWS_SECRET_ACCESS_KEY", "k".repeat(40));
        let signing = Signing {
            access_key_id: &id,
            secret_access_key: &key,
            session_token: None,
            region: "eu-west-1",
            service: "lambda",
        };
        let now: Timestamp = "2026-12-10T12:00:00Z".parse().unwrap();
        let url = "https://lambda.eu-west-1.amazonaws.com/";
        let mut signatures = [
            Method::Get,
            Method::Post,
            Method::Put,
            Method::Patch,
            Method::Delete,
        ]
        .map(|method| {
            let request = Request::new(method, SecretText::plain(url));
            header(
                &signed(request, None, &[], &signing, now).unwrap(),
                "Authorization",
            )
        })
        .to_vec();
        signatures.sort();
        signatures.dedup();
        assert_eq!(signatures.len(), 5);
    }

    #[test]
    fn a_key_id_or_a_session_token_no_header_can_carry_leaves_the_request_unsigned_and_unsent() {
        let key = Secret::named("AWS_SECRET_ACCESS_KEY", "k".repeat(40));
        let id = Secret::named("AWS_ACCESS_KEY_ID", "id");
        let now: Timestamp = "2026-11-28T12:00:00Z".parse().unwrap();
        let url = "https://email.eu-west-1.amazonaws.com/v2/email/account";
        let sign = |id: &Secret<String>, token: Option<&Secret<String>>, region: &str| {
            let signing = Signing {
                access_key_id: id,
                secret_access_key: &key,
                session_token: token,
                region,
                service: "ses",
            };
            signed(
                Request::new(Method::Get, SecretText::plain(url)),
                None,
                &[],
                &signing,
                now,
            )
            .map(|_| ())
        };
        for held in ["id\r\nX-Injected: 1", "id\u{e9}", " id"] {
            let uncarried = Secret::named("AWS_ACCESS_KEY_ID", held);
            assert_eq!(
                sign(&uncarried, None, "eu-west-1"),
                Err(Unsigned::Uncarried("AWS_ACCESS_KEY_ID".to_owned()))
            );
            let token = Secret::named("AWS_SESSION_TOKEN", held);
            let refused = sign(&id, Some(&token), "eu-west-1").unwrap_err();
            assert_eq!(refused, Unsigned::Uncarried("AWS_SESSION_TOKEN".to_owned()));
            assert_eq!(
                refused.to_string(),
                "the secret AWS_SESSION_TOKEN holds a character no header can carry, so no request is signed with it"
            );
        }
        let refused = sign(&id, None, "eu west").unwrap_err();
        assert!(matches!(refused, Unsigned::Refused(_)), "{refused:?}");
        assert!(
            refused
                .to_string()
                .starts_with("the request could not be signed: "),
            "{refused}"
        );
    }

    #[test]
    fn a_preview_carries_the_headers_a_signed_request_does_in_the_same_order() {
        let now: Timestamp = "2026-11-28T12:00:00Z".parse().unwrap();
        let request = || {
            Request::new(
                Method::Post,
                SecretText::plain("https://dynamodb.eu-west-1.amazonaws.com/"),
            )
            .header("User-Agent", SecretText::plain("herald"))
        };
        let id = Secret::named("AWS_ACCESS_KEY_ID", "id");
        let key = Secret::named("AWS_SECRET_ACCESS_KEY", "k".repeat(40));
        let token = Secret::named("AWS_SESSION_TOKEN", "session");
        let standing = Secret::named("AWS_ACCESS_KEY_ID", STAND_IN);
        let standing_key = Secret::named("AWS_SECRET_ACCESS_KEY", STAND_IN);
        let standing_token = Secret::named("AWS_SESSION_TOKEN", STAND_IN);
        let keyed = Signing {
            access_key_id: &id,
            secret_access_key: &key,
            session_token: Some(&token),
            region: "eu-west-1",
            service: "dynamodb",
        };
        let previewing = Signing {
            access_key_id: &standing,
            secret_access_key: &standing_key,
            session_token: Some(&standing_token),
            ..keyed.clone()
        };
        let json = Some("application/x-amz-json-1.0");
        let target = [("Target", "DynamoDB_20120810.GetItem")];
        let names = |request: &Request| {
            request
                .headers
                .iter()
                .map(|(name, _)| name.clone())
                .collect::<Vec<_>>()
        };
        let sent = signed(request(), json, &target, &keyed, now).unwrap();
        let previewed = signed(request(), json, &target, &previewing, now).unwrap();
        assert_eq!(
            names(&sent),
            [
                "User-Agent",
                "Content-Type",
                "X-Amz-Target",
                "X-Amz-Date",
                "X-Amz-Security-Token",
                "Authorization"
            ]
        );
        assert_eq!(names(&previewed), names(&sent));
        assert_eq!(header(&previewed, "User-Agent"), "herald");
        assert_eq!(header(&previewed, "X-Amz-Date"), "20261128T120000Z");
        assert_eq!(
            format!("{:?}", previewed.headers.get("Authorization").unwrap()),
            format!("{:?}", SecretText::plain("AWS4-HMAC-SHA256 Credential=")
                .and_secret(standing.clone())
                .and("/20261128/eu-west-1/dynamodb/aws4_request, SignedHeaders=content-type;host;x-amz-date;x-amz-security-token;x-amz-target, Signature="))
        );
    }

    #[test]
    fn an_escaped_path_is_signed_as_its_canonical_uri_escapes_it_again() {
        use lunarlight_aws::{Escaping, PathForm, Payload, Rules, TokenPlace};
        let id = Secret::named("AWS_ACCESS_KEY_ID", "id");
        let key = Secret::named("AWS_SECRET_ACCESS_KEY", "k".repeat(40));
        let now: Timestamp = "2026-11-28T12:00:00Z".parse().unwrap();
        let url = |path: &str| {
            SecretText::plain(format!(
                "https://bedrock-runtime.eu-west-1.amazonaws.com/model/{path}/converse"
            ))
        };
        let signing = Signing {
            access_key_id: &id,
            secret_access_key: &key,
            session_token: None,
            region: "eu-west-1",
            service: "bedrock",
        };
        let sent = signed(
            Request::new(Method::Post, url("anthropic.claude-x-v1%3A0")),
            Some("application/json"),
            &[],
            &signing,
            now,
        )
        .unwrap();
        let as_written = Rules {
            path: PathForm::AsWritten,
            escaping: Escaping::Once,
            payload: Payload::Signed,
            session: TokenPlace::Signed,
        };
        let canonical = Request::new(Method::Post, url("anthropic.claude-x-v1%253A0"))
            .header("Content-Type", SecretText::plain("application/json"));
        let expected = Signer::new(
            Credentials::new(id.clone(), key.clone()),
            "eu-west-1",
            "bedrock",
        )
        .unwrap()
        .with_rules(as_written)
        .signature(&canonical, now)
        .unwrap();
        assert_eq!(
            header(&sent, "Authorization")
                .rsplit_once("Signature=")
                .map(|(_, value)| value.to_owned()),
            Some(expected.value().expose().clone())
        );
    }
}
