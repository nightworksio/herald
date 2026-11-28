//! How a destination of this kind is first set up (ADR-0091).

use herald_kinds::{Answer, Ask, Lands, Variant};

/// An email destination's first ways in: Amazon SES, Mailgun, Gmail with a
/// refresh token or a Workspace service account, and Microsoft Graph.
pub(crate) const VARIANTS: &[Variant] = &[
    Variant {
        name: "ses",
        described: "Amazon SES in one region, with an access key that may send from a verified address",
        reads_back: false,
        asks: &[
            Ask {
                key: "transport",
                asked: "How each message leaves",
                example: "ses",
                answer: Answer::Fixed { value: "ses" },
                lands: Lands::Destination,
            },
            Ask::text(
                "from",
                "The address each message is from, verified in Amazon SES",
                "herald <releases@example.org>",
                Lands::Destination,
            ),
            Ask::text(
                "region",
                "The AWS region Amazon SES sends from",
                "eu-west-1",
                Lands::Destination,
            ),
            Ask::secret(
                "access_key_id",
                "The secret that holds the access key's id",
                "AWS_ACCESS_KEY_ID",
            ),
            Ask::secret(
                "secret_access_key",
                "The secret that holds the secret access key",
                "AWS_SECRET_ACCESS_KEY",
            ),
            Ask::text(
                "to",
                "The address each message goes to",
                "team@example.org",
                Lands::Route,
            ),
        ],
    },
    Variant {
        name: "mailgun",
        described: "Mailgun, with a domain sending key of a domain it verified",
        reads_back: false,
        asks: &[
            Ask {
                key: "transport",
                asked: "How each message leaves",
                example: "mailgun",
                answer: Answer::Fixed { value: "mailgun" },
                lands: Lands::Destination,
            },
            Ask::text(
                "from",
                "The address each message is from, of the domain Mailgun sends as",
                "herald <releases@mg.example.org>",
                Lands::Destination,
            ),
            Ask::text(
                "region",
                "The Mailgun region the domain was made in, us, eu or au",
                "eu",
                Lands::Destination,
            ),
            Ask::text(
                "domain",
                "The Mailgun domain each message is sent as",
                "mg.example.org",
                Lands::Destination,
            ),
            Ask::secret(
                "api_key",
                "The secret that holds the Mailgun API key",
                "MAILGUN_API_KEY",
            ),
            Ask::text(
                "to",
                "The address each message goes to",
                "team@example.org",
                Lands::Route,
            ),
        ],
    },
    Variant {
        name: "gmail",
        described: "Gmail, with a refresh token the sending user granted an OAuth client the gmail.send scope",
        reads_back: false,
        asks: &[
            Ask {
                key: "transport",
                asked: "How each message leaves",
                example: "gmail",
                answer: Answer::Fixed { value: "gmail" },
                lands: Lands::Destination,
            },
            Ask::text(
                "from",
                "The address each message is from: the Gmail user's, or an address it may send as",
                "herald <releases@example.org>",
                Lands::Destination,
            ),
            Ask::text(
                "client_id",
                "The id of the OAuth client the refresh token was granted to",
                "123-abc.apps.googleusercontent.com",
                Lands::Destination,
            ),
            Ask::secret(
                "client_secret",
                "The secret that holds the OAuth client's secret",
                "GMAIL_CLIENT_SECRET",
            ),
            Ask::secret(
                "refresh_token",
                "The secret that holds the refresh token",
                "GMAIL_REFRESH_TOKEN",
            ),
            Ask::text(
                "to",
                "The address each message goes to",
                "team@example.org",
                Lands::Route,
            ),
        ],
    },
    Variant {
        name: "gmail-service-account",
        described: "Gmail in a Google Workspace domain, as a service account delegated the gmail.send scope",
        reads_back: false,
        asks: &[
            Ask {
                key: "transport",
                asked: "How each message leaves",
                example: "gmail",
                answer: Answer::Fixed { value: "gmail" },
                lands: Lands::Destination,
            },
            Ask::text(
                "from",
                "The address each message is from: the Workspace user's the service account acts for",
                "herald <releases@example.org>",
                Lands::Destination,
            ),
            Ask::text(
                "service_account",
                "The service account's address",
                "herald@project.iam.gserviceaccount.com",
                Lands::Destination,
            ),
            Ask::secret(
                "private_key",
                "The secret that holds the private key of the service account's key file",
                "GMAIL_PRIVATE_KEY",
            ),
            Ask::text(
                "to",
                "The address each message goes to",
                "team@example.org",
                Lands::Route,
            ),
        ],
    },
    Variant {
        name: "graph",
        described: "Microsoft 365, through Microsoft Graph as an app granted Mail.Send",
        reads_back: false,
        asks: &[
            Ask {
                key: "transport",
                asked: "How each message leaves",
                example: "graph",
                answer: Answer::Fixed { value: "graph" },
                lands: Lands::Destination,
            },
            Ask::text(
                "from",
                "The address each message is from: the mailbox the app sends from",
                "herald <releases@contoso.com>",
                Lands::Destination,
            ),
            Ask::text(
                "tenant",
                "The Microsoft Entra tenant the app is registered in, its id or a domain of it",
                "contoso.onmicrosoft.com",
                Lands::Destination,
            ),
            Ask::text(
                "client_id",
                "The app registration's id",
                "0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9",
                Lands::Destination,
            ),
            Ask::secret(
                "client_secret",
                "The secret that holds the app's client secret",
                "GRAPH_CLIENT_SECRET",
            ),
            Ask::text(
                "to",
                "The address each message goes to",
                "team@example.org",
                Lands::Route,
            ),
        ],
    },
];
