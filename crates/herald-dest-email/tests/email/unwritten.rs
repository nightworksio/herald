//! A request Lunarlight's mail cannot write, for a credential no header
//! carries or a base no request reaches, is never sent, and says why.

use herald_core::{Sent, Step};
use herald_dest_email::{Carrier, Credentials, Email, Mailgun, Postmark, Resend, Ses, hosted};
use herald_testing::ScriptedHttp;
use lunarlight_secret::Secret;

use crate::common::{addressed, named, sent};

fn refused(carrier: impl Into<Carrier>) -> (Sent, usize) {
    let http = ScriptedHttp::new(Vec::new());
    let said = sent(&Email::new(addressed(named()), carrier), &http, &Step::Post);
    (said, http.requests().len())
}

#[test]
fn a_credential_no_header_carries_sends_nothing() {
    let unheld = || Secret::named("KEY", "a\nb".to_owned());
    let said = |provider: &str| {
        Sent::Refused(format!(
            "{provider}: the credential is empty, or holds a character its header cannot carry \
             as it is written"
        ))
    };
    assert_eq!(
        refused(Postmark::new("https://api.postmarkapp.com", unheld())),
        (said("Postmark"), 0)
    );
    assert_eq!(
        refused(Resend::new("https://api.resend.com", unheld())),
        (said("Resend"), 0)
    );
    assert_eq!(
        refused(Mailgun::new(
            hosted("us").unwrap(),
            "mg.example.org",
            unheld()
        )),
        (said("Mailgun"), 0)
    );
}

#[test]
fn a_base_no_request_reaches_sends_nothing() {
    let credentials = Credentials {
        access_key_id: Secret::named("AWS_ACCESS_KEY_ID", "AKIDEXAMPLE".to_owned()),
        secret_access_key: Secret::named("AWS_SECRET_ACCESS_KEY", "secret".to_owned()),
        session_token: None,
    };
    let ses = Ses::new("ftp://email.example.org", "eu-west-1", credentials, None);
    assert_eq!(
        refused(ses),
        (
            Sent::Refused(
                "Amazon SES: the base URL is not https, or plain http to this machine".to_owned()
            ),
            0
        )
    );
}
