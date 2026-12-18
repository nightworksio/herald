use lunarlight_mail::{
    Error, Kind, MOST_ADDRESS, MOST_LABEL, MOST_LOCAL, MOST_NAME, MOST_RECIPIENTS, Mailbox,
};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, de};

/// The printable ASCII an atom holds besides letters and digits
/// (RFC 5322 §3.2.3, `atext`).
const ATEXT: &str = "!#$%&'*+-/=?^_`{|}~";

/// Why `error` refuses a text as an address or a mailbox, or a route's
/// lists as recipients, as herald says it: a predicate of what it refuses
/// that never repeats it.
#[must_use]
pub fn unparsed(error: &Error) -> String {
    match error.reason() {
        Kind::Empty => "is empty".to_owned(),
        Kind::Control => "holds a control character, such as a line break".to_owned(),
        Kind::Unaddressed => {
            "is no address: write it as local@domain or as Name <local@domain>".to_owned()
        }
        Kind::BadLocal => format!(
            "has a local part herald does not write: letters, digits and {ATEXT} in runs joined \
             by single dots, at most {MOST_LOCAL} bytes"
        ),
        Kind::BadDomain => format!(
            "has a domain herald does not write: labels of ASCII letters, digits and hyphens \
             joined by single dots, each at most {MOST_LABEL} bytes and starting and ending with \
             a letter or digit; write an international domain in its xn-- form"
        ),
        Kind::TooLong => format!("is longer than the {MOST_ADDRESS} bytes an address holds"),
        Kind::BadName => format!(
            "has a display name herald does not write: at most {MOST_NAME} bytes, with no \
             control character, line separator, quote, backslash, < or >"
        ),
        Kind::NoRecipient => {
            "names no recipient: give `to`, `cc` or `bcc` at least one address".to_owned()
        }
        Kind::TooManyRecipients => format!(
            "names more than the {MOST_RECIPIENTS} recipients every mail server takes in one \
             message"
        ),
        Kind::RepeatedRecipient => "names one address twice among `to`, `cc` and `bcc`".to_owned(),
        _ => error.to_string(),
    }
}

/// Whether `text` is a host name: labels of letters, digits and hyphens, none
/// starting or ending with a hyphen, joined by single dots (RFC 1123 §2.1,
/// RFC 5321 §4.1.2 `Domain`).
pub(crate) fn host_name(text: &str) -> bool {
    text.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= MOST_LABEL
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    })
}

/// The mailbox `text` writes, for a reader of the config, its address
/// beyond ASCII checked as the config loads: why it is none, without
/// repeating it, otherwise.
pub(crate) fn read<E: de::Error>(text: &str) -> Result<Mailbox, E> {
    Mailbox::parse_utf8(text)
        .map_err(|error| E::custom(format!("the address {}", unparsed(&error))))
}

/// The mailbox the config writes at a key.
pub(crate) fn configured<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Mailbox, D::Error> {
    Configured::deserialize(deserializer).map(|configured| configured.0)
}

/// The mailbox the config writes at a key it may leave out.
pub(crate) fn configured_if<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Mailbox>, D::Error> {
    Option::<Configured>::deserialize(deserializer).map(|given| given.map(|given| given.0))
}

/// A mailbox as the config writes it: `local@domain` or
/// `Name <local@domain>`.
pub(crate) struct Configured(pub(crate) Mailbox);

impl<'de> Deserialize<'de> for Configured {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        read(&String::deserialize(deserializer)?).map(Self)
    }
}

impl JsonSchema for Configured {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Mailbox".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "An address, written local@domain or Name <local@domain>.",
            "type": "string",
            "minLength": 3
        })
    }
}
