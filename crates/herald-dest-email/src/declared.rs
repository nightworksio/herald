//! What an email destination may do through each transport (ADR-0100).

use herald_kinds::{Call, Host, Job, Permit, When, call};
use lunarlight_http::Method;

const SES: When = When::Is("transport", "ses");
const MAILGUN: When = When::Is("transport", "mailgun");
const GMAIL: When = When::Is("transport", "gmail");
const GRAPH: When = When::Is("transport", "graph");
const POSTMARK: When = When::Is("transport", "postmark");
const RESEND: When = When::Is("transport", "resend");
const SMTP: When = When::Is("transport", "smtp");
const SES_ACTIONS: &str = "https://docs.aws.amazon.com/service-authorization/latest/reference/list_amazonsimpleemailservicev2.html";
const MAILGUN_RBAC: &str = "https://documentation.mailgun.com/docs/mailgun/user-manual/api-key-mgmt/rbac-mgmt#rbac-api-key-permissions-by-role";
const POSTMARK_TOKEN: &str = "https://postmarkapp.com/developer/api/overview#authentication";
const RESEND_KEYS: &str = "https://resend.com/docs/api-reference/api-keys/create-api-key";
const RESEND_ERRORS: &str = "https://resend.com/docs/api-reference/errors";
const GOOGLE_TOKEN: Call = call(Method::Post, "/token");
const MICROSOFT_TOKEN: Call = call(Method::Post, "/{}/oauth2/v2.0/token");

/// What an email destination may do.
pub(crate) const PERMITS: &[Permit] = &[
    Permit {
        feature: "send each announcement through Amazon SES",
        platform_permission: &[
            "`ses:SendEmail`, `ses:SendRawEmail` or `ses:SendTemplatedEmail` on the sending identity",
        ],
        why: "AWS maps SES v2's SendEmail operation to these three IAM actions and does not say which of them a request with raw content is checked against",
        documented: &[
            SES_ACTIONS,
            "https://docs.aws.amazon.com/ses/latest/dg/control-user-access.html",
        ],
        when: SES,
        job: Job::Apart,
        calls: &[call(Method::Post, "/v2/email/outbound-emails")],
    },
    Permit {
        feature: "read the account's sending status for doctor",
        platform_permission: &["`ses:GetAccount`"],
        why: "AWS maps SES v2's GetAccount operation to this IAM action",
        documented: &[SES_ACTIONS],
        when: SES,
        job: Job::Apart,
        calls: &[call(Method::Get, "/v2/email/account")],
    },
    Permit {
        feature: "send each announcement through Mailgun",
        platform_permission: &[
            "the domain's sending key, an account key whose role holds Messages Read/Write (Admin or Developer), or the primary account key",
        ],
        why: "a domain sending key sends by `messages.mime` for its own domain alone; Mailgun's role table names categories, not each endpoint",
        documented: &[
            "https://documentation.mailgun.com/docs/mailgun/api-reference/authentication",
            MAILGUN_RBAC,
        ],
        when: MAILGUN,
        job: Job::Apart,
        calls: &[call(Method::Post, "/v3/{}/messages.mime")],
    },
    Permit {
        feature: "read the sending domain for doctor",
        platform_permission: &[
            "an account key whose role holds Domains Read (every role), or the primary account key; whether a domain sending key may, Mailgun's pages contradict each other",
        ],
        why: "one Mailgun page says a domain sending key only sends by `/messages` and `/messages.mime`, another that it has access to various API endpoints like other keys",
        documented: &[
            MAILGUN_RBAC,
            "https://documentation.mailgun.com/docs/mailgun/user-manual/api-key-mgmt/rbac-mgmt#domain-sending-keys",
            "https://documentation.mailgun.com/docs/mailgun/api-reference/authentication#domain-sending-keys",
        ],
        when: MAILGUN,
        job: Job::Apart,
        calls: &[call(Method::Get, "/v4/domains/{}")],
    },
    Permit {
        feature: "send each announcement through the Gmail API",
        platform_permission: &[
            "the scope `https://www.googleapis.com/auth/gmail.send`, which herald asks for: granted to the refresh token, or delegated domain-wide to the service account by a Google Workspace super administrator",
        ],
        why: "Gmail's send method takes one of four scopes, `gmail.send` the narrowest",
        documented: &[
            "https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.messages/send#authorization-scopes",
            "https://developers.google.com/identity/protocols/oauth2/service-account#delegatingauthority",
        ],
        when: GMAIL,
        job: Job::Apart,
        calls: &[
            GOOGLE_TOKEN,
            call(Method::Post, "/upload/gmail/v1/users/me/messages/send"),
        ],
    },
    Permit {
        feature: "send each announcement through Microsoft Graph",
        platform_permission: &[
            "the application permission `Mail.Send`, granted by an administrator",
        ],
        why: "Graph's sendMail takes Mail.Send as its least and only application permission, and the client credentials grant issues the application permissions configured",
        documented: &[
            "https://learn.microsoft.com/en-us/graph/api/user-sendmail?view=graph-rest-1.0#permissions",
            "https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-client-creds-grant-flow#first-case-access-token-request-with-a-shared-secret",
        ],
        when: GRAPH,
        job: Job::Apart,
        calls: &[
            MICROSOFT_TOKEN,
            call(Method::Post, "/v1.0/users/{}/sendMail"),
        ],
    },
    Permit {
        feature: "send each announcement through Postmark, and read its server for doctor",
        platform_permission: &["the server's Server Token"],
        why: "Postmark's send and server endpoints require server level privileges, which the Server Token holds",
        documented: &[
            "https://postmarkapp.com/developer/api/email-api#send-a-single-email",
            "https://postmarkapp.com/developer/api/server-api#get-server",
            POSTMARK_TOKEN,
        ],
        when: POSTMARK,
        job: Job::Apart,
        calls: &[call(Method::Post, "/email"), call(Method::Get, "/server")],
    },
    Permit {
        feature: "send each announcement through Resend",
        platform_permission: &["an API key with sending access or full access"],
        why: "a key restricted to sending can only send emails",
        documented: &[RESEND_KEYS],
        when: RESEND,
        job: Job::Apart,
        calls: &[call(Method::Post, "/emails")],
    },
    Permit {
        feature: "read a sent email's Message-ID, which threads its later parts, and the domains for doctor",
        platform_permission: &[
            "an API key with full access; with a sending key the later parts are sent unthreaded and doctor says so",
        ],
        why: "Resend answers a key restricted to sending with `restricted_api_key` for anything but sending",
        documented: &[RESEND_ERRORS, RESEND_KEYS],
        when: RESEND,
        job: Job::Apart,
        calls: &[
            call(Method::Get, "/emails/{}"),
            call(Method::Get, "/domains"),
        ],
    },
    Permit {
        feature: "send by SMTP, signed in by Google's XOAUTH2",
        platform_permission: &[
            "the scope `https://mail.google.com/`: granted to the refresh token, or delegated domain-wide to the service account",
        ],
        why: "Google's SMTP access takes that scope alone",
        documented: &[
            "https://developers.google.com/workspace/gmail/imap/xoauth2-protocol#oauth_20_scopes",
        ],
        when: When::All(&[SMTP, When::Is("oauth", "google")]),
        job: Job::Apart,
        calls: &[GOOGLE_TOKEN],
    },
    Permit {
        feature: "send by SMTP, signed in by Microsoft's XOAUTH2",
        platform_permission: &[
            "the Office 365 Exchange Online application permission `SMTP.SendAsApp`, the mailbox granted to the app's service principal with `Add-MailboxPermission`, and `Add-RecipientPermission` where it sends as another address",
        ],
        why: "Exchange Online takes SMTP from an app by that permission for the mailboxes an administrator grants it, its token asked for `https://outlook.office365.com/.default`",
        documented: &[
            "https://learn.microsoft.com/en-us/exchange/client-developer/legacy-protocols/how-to-authenticate-an-imap-pop-smtp-application-by-using-oauth#add-the-pop-imap-or-smtp-permissions-to-your-microsoft-entra-application",
        ],
        when: When::All(&[SMTP, When::Is("oauth", "microsoft")]),
        job: Job::Apart,
        calls: &[MICROSOFT_TOKEN],
    },
    Permit {
        feature: "send by SMTP, signed in by password where the server asks",
        platform_permission: &[
            "an account the SMTP server lets submit mail from the sender's address",
        ],
        why: "SMTP submission is the server's own to allow; herald makes no HTTP request for it",
        documented: &["https://www.rfc-editor.org/rfc/rfc4954.html"],
        when: When::All(&[SMTP, When::Unset("oauth")]),
        job: Job::Apart,
        calls: &[],
    },
];

/// The hosts an email destination calls.
pub(crate) const HOSTS: &[Host] = &[
    Host {
        origin: "`{endpoint=https://email.{region}.amazonaws.com}`, `email-fips` where `fips`, the dual-stack name where `dual_stack`",
        when: SES,
    },
    Host {
        origin: "`{endpoint=https://api.mailgun.net}`, `https://api.eu.mailgun.net` or `https://api.au.mailgun.net` by `region`",
        when: MAILGUN,
    },
    Host {
        origin: "https://oauth2.googleapis.com",
        when: When::Any(&[GMAIL, When::All(&[SMTP, When::Is("oauth", "google")])]),
    },
    Host {
        origin: "https://gmail.googleapis.com",
        when: GMAIL,
    },
    Host {
        origin: "the cloud's sign-in service: https://login.microsoftonline.com, https://login.microsoftonline.us in GCC High and DoD, https://login.chinacloudapi.cn in China",
        when: When::Any(&[GRAPH, When::All(&[SMTP, When::Is("oauth", "microsoft")])]),
    },
    Host {
        origin: "the cloud's Graph: https://graph.microsoft.com, https://graph.microsoft.us in GCC High, https://dod-graph.microsoft.us in DoD, https://microsoftgraph.chinacloudapi.cn in China",
        when: GRAPH,
    },
    Host {
        origin: "{endpoint=https://api.postmarkapp.com}",
        when: POSTMARK,
    },
    Host {
        origin: "{endpoint=https://api.resend.com}",
        when: RESEND,
    },
    Host {
        origin: "{host}:{port}, by SMTP",
        when: SMTP,
    },
];

/// What an email destination's requests carry.
pub(crate) const CARRIES: &[&str] = &[
    "each announcement as one MIME message: its sender, its recipients or the address of the person its event names that the route mentions, its subject, its text and HTML parts, and the headers that thread its later parts",
    "the transport's credential, to its own host alone: a request signed by AWS Signature Version 4, a Basic or bearer API key, a server token, a client secret or service account assertion to the sign-in service, or an SMTP password or XOAUTH2 token",
    "herald's `User-Agent`, on each HTTP request",
];

#[cfg(test)]
mod tests {
    use std::path::Path;

    use herald_testing::{path_of, unwritten};
    use jiff::Timestamp;
    use lunarlight_mail::vendors::{Api, Extras};
    use lunarlight_mail::{Mailbox, Message, MessageId, Recipients};
    use lunarlight_secret::Secret;

    use super::*;

    /// The method and path of each request Lunarlight's mail API writes for
    /// a message through the providers herald sends through by it.
    fn written_by_lunarlight() -> Vec<(Method, String)> {
        let to = Mailbox::parse("to@example.org").unwrap();
        let message = Message::new(
            Mailbox::parse("from@example.org").unwrap(),
            Recipients::new(vec![to], Vec::new(), Vec::new()).unwrap(),
            MessageId::new("id", "example.org").unwrap(),
            Timestamp::UNIX_EPOCH,
        )
        .subject("subject")
        .text("text");
        let token = || Secret::named("TOKEN", "t".repeat(36));
        [
            Api::ses("https://email.eu-west-1.amazonaws.com"),
            Api::mailgun("example.org", &token()),
            Api::gmail_me(token()),
            Api::graph("from@example.org", token()),
            Api::postmark(token()),
            Api::resend(token()),
        ]
        .into_iter()
        .map(|api| api.unwrap().request(&message, &Extras::new()).unwrap())
        .map(|request| (request.method, path_of(&request.url.redacted())))
        .collect()
    }

    #[test]
    fn every_declared_path_is_in_its_code_or_a_request_lunarlight_writes_for_it() {
        let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let calls = || PERMITS.iter().flat_map(|permit| permit.calls);
        let unwritten = unwritten(
            calls().map(|call| call.path),
            &[
                &crate_dir.join("src"),
                &crate_dir.join("../herald-oauth/src"),
            ],
        )
        .unwrap();
        let written = written_by_lunarlight();
        let unmade: Vec<&String> = unwritten
            .iter()
            .filter(|path| {
                !calls()
                    .filter(|call| call.path == path.as_str())
                    .any(|call| {
                        written
                            .iter()
                            .any(|(method, path)| call.matches(method.as_str(), path))
                    })
            })
            .collect();
        assert_eq!(unmade, Vec::<&String>::new());
    }
}
