use lunarlight_mail::{Error, Kind, Mechanism, Stage};

use crate::message::Position;

/// An SMTP server, as a refusal names it.
pub const SMTP: &str = "the SMTP server";

/// Why a server whose bytes are no SMTP reply is sent nothing more.
pub const UNREADABLE: &str = "the SMTP server answered with something that is no SMTP reply";

/// Why a server whose reply is longer than herald reads is sent nothing
/// more.
pub const LONGER: &str = "the SMTP server answered with a reply longer than herald reads";

/// Why a server that sent more after its answer to STARTTLS, before TLS
/// began, is sent nothing: someone between may have added it (RFC 3207
/// §6).
pub const INJECTED: &str = "the SMTP server sent more after its answer to STARTTLS, before TLS began, which someone between may have added, so herald sends nothing";

/// Why a server that does not offer STARTTLS is not sent to (RFC 3207 §6).
pub const STRIPPED: &str = "the SMTP server does not offer STARTTLS, which tls = \"starttls\" requires, so herald sends nothing; someone between may have removed it, or the server takes TLS on another port";

/// `error`, which ended a session signing in by `mechanism` and sending to
/// the recipients at `places`, as herald says it: by the stage and the
/// server's codes, and a recipient by its place, never by the server's
/// words.
pub(crate) fn refused(error: &Error, mechanism: Mechanism, places: &[Position]) -> String {
    match error.reason() {
        Kind::UnreadableReply => UNREADABLE.to_owned(),
        Kind::ReplyTooLong => LONGER.to_owned(),
        Kind::Injected => INJECTED.to_owned(),
        Kind::NoStartTls => STRIPPED.to_owned(),
        Kind::NoMechanism => format!(
            "{SMTP} does not offer AUTH {}; set auth to a mechanism it offers",
            mechanism.name()
        ),
        Kind::NoSmtpUtf8 => {
            format!(
                "{SMTP} does not offer SMTPUTF8, which an address beyond ASCII needs (RFC 6531)"
            )
        }
        Kind::TooLarge => match error.sizes() {
            Some((length, most)) => format!(
                "{SMTP} takes messages of at most {most} bytes, and this one is {length}; set \
                 max_bytes to at most {most}"
            ),
            None => error.to_string(),
        },
        Kind::Refused | Kind::Transient => {
            let what = match (error.stage(), error.recipient()) {
                (Some(Stage::Recipient), Some(index)) => {
                    let place = places
                        .get(index)
                        .map_or_else(String::new, ToString::to_string);
                    format!("refused {place}, so herald sent the message to no one")
                }
                (stage, _) => answered(stage).to_owned(),
            };
            let code = error
                .code()
                .map_or_else(String::new, |code| code.to_string());
            let named = match error.enhanced() {
                Some(enhanced) => format!("{code} {enhanced}"),
                None => code,
            };
            format!("{SMTP} {what}, answering {named}")
        }
        _ => error.to_string(),
    }
}

/// What the server did at `stage` that herald did not need.
const fn answered(stage: Option<Stage>) -> &'static str {
    match stage {
        Some(Stage::Greeting) => "greeted herald",
        Some(Stage::Hello) => "answered EHLO",
        Some(Stage::StartTls) => "answered STARTTLS",
        Some(Stage::Auth) => "refused herald's sign-in",
        Some(Stage::Mail) => "answered MAIL FROM",
        Some(Stage::Data) => "answered DATA",
        _ => "answered the message",
    }
}
