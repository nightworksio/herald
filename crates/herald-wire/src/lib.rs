//! What every herald source shares (ADR-0001, ADR-0003): reading a bounded
//! JSON answer or YAML document, checking an answer's status, the error
//! that names what was read, reading a listing back (ADR-0128), the
//! requests GitHub's REST API, Forgejo's API and GitLab's REST API take,
//! which their stores share too, and the OCI Distribution API a registry
//! serves.

pub mod back;
mod error;
pub mod forgejo;
pub mod git;
pub mod github;
pub mod github_app;
pub mod gitlab;
pub mod link;
pub mod oci;
pub mod yaml;

pub use error::SourceError;

use std::num::NonZeroUsize;

use herald_core::Size;
use herald_ports::Response;
use serde::de::DeserializeOwned;

/// The newest releases or versions one poll reads (ADR-0003).
pub const PAGE: usize = 30;

/// The most pages of a listing one poll reads, where each it reads holds
/// nothing the poll before had read (ADR-0128).
pub const PAGES: usize = 4;

/// The most bytes of an answer a source reads and parses, where its answers
/// are not known to run larger (ADR-0003).
pub const PARSE_LIMIT: usize = 4_194_304;

/// How a source reads one poll: how many of the newest entries it asks
/// for, how many identities its cursor remembers, and the most of an answer
/// it parses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    /// How many of the newest entries one poll reads.
    pub page: usize,
    /// The most pages of a listing one poll reads, where each it reads
    /// holds nothing the poll before had read (ADR-0128).
    pub pages: usize,
    /// How many identities the cursor remembers, newest first.
    pub remembered: usize,
    /// The most bytes of an answer it parses.
    pub parse: usize,
}

impl Reading {
    /// How many identities a cursor remembers where the config says
    /// nothing.
    pub const REMEMBERED: usize = 500;

    /// What a source's options give, each where it is given, and the
    /// defaults otherwise, `parse` among them.
    #[must_use]
    pub fn of(
        page: Option<NonZeroUsize>,
        remembered: Option<NonZeroUsize>,
        parse: Option<Size>,
        default_parse: usize,
    ) -> Self {
        Self {
            page: page.map_or(PAGE, NonZeroUsize::get),
            pages: PAGES,
            remembered: remembered.map_or(Self::REMEMBERED, NonZeroUsize::get),
            parse: parse.map_or(default_parse, |parse| parse.0),
        }
    }

    /// It, reading at most `pages` pages of a listing where they are
    /// given, and [`PAGES`] otherwise (ADR-0128).
    #[must_use]
    pub fn paging(self, pages: Option<NonZeroUsize>) -> Self {
        Self {
            pages: pages.map_or(PAGES, NonZeroUsize::get),
            ..self
        }
    }

    /// Whether the reading is sound for a source whose answers parse
    /// `default_parse` bytes by default.
    ///
    /// # Errors
    ///
    /// When the cursor remembers fewer identities than a poll reads, so it
    /// could forget one it just read, `pages` passes four times its
    /// default, or `parse` passes four times its default.
    pub fn check(&self, default_parse: usize) -> Result<(), String> {
        if self.remembered < self.page {
            return Err(format!(
                "the cursor remembers {} identities, fewer than the {} one poll reads; make remembered at least page",
                self.remembered, self.page
            ));
        }
        let pages = PAGES.saturating_mul(4);
        if self.pages > pages {
            return Err(format!(
                "make pages at most {pages}, four times its default"
            ));
        }
        let most = default_parse.saturating_mul(4);
        if self.parse > most {
            return Err(format!(
                "make parse at most {}, four times its default",
                Size::written(most)
            ));
        }
        Ok(())
    }
}

/// `bytes` read as JSON, refused where they are more than `limit` bytes.
///
/// # Errors
///
/// When the bytes are too many, or are not the JSON `T` reads.
pub fn read<T: DeserializeOwned>(
    what: &'static str,
    limit: usize,
    bytes: &[u8],
) -> Result<T, SourceError> {
    if bytes.len() > limit {
        return Err(SourceError::TooLarge { what, limit });
    }
    serde_json::from_slice(bytes).map_err(|error| SourceError::Unreadable {
        what,
        reason: error.to_string(),
    })
}

/// Whether `response` is an answer, and not a refusal or a failure.
///
/// # Errors
///
/// When its status is not a success.
pub fn answered(what: &'static str, response: &Response) -> Result<(), SourceError> {
    if response.succeeded() {
        Ok(())
    } else {
        Err(SourceError::Answered {
            what,
            status: response.status,
        })
    }
}

/// The validators `response` answered with, each where a request can carry
/// it back, as Lunarlight's [`lunarlight_http::Validators::of`] takes them:
/// an `ETag` past ASCII, which no client sends, is not kept.
#[must_use]
pub fn validators(response: &Response) -> herald_core::Validators {
    let answer = lunarlight_http::Response {
        status: response.status,
        headers: lunarlight_http::Headers::received(response.headers.clone()),
        body: None,
    };
    held(&lunarlight_http::Validators::of(&answer))
}

/// `validators` as herald keeps them.
fn held(validators: &lunarlight_http::Validators) -> herald_core::Validators {
    herald_core::Validators {
        etag: validators.etag().map(ToOwned::to_owned),
        last_modified: validators.last_modified().map(ToOwned::to_owned),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use herald_core::Problem;

    fn answer(status: u16) -> Response {
        Response {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    #[test]
    fn an_answer_s_validators_are_kept_where_a_request_can_carry_them_back() {
        let answered = |etag: &str| Response {
            headers: vec![
                ("ETag".to_owned(), etag.to_owned()),
                (
                    "Last-Modified".to_owned(),
                    "Wed, 18 Nov 2026 08:00:00 GMT".to_owned(),
                ),
            ],
            ..answer(200)
        };
        assert_eq!(
            validators(&answered("\"v1\"")),
            herald_core::Validators {
                etag: Some("\"v1\"".to_owned()),
                last_modified: Some("Wed, 18 Nov 2026 08:00:00 GMT".to_owned()),
            }
        );
        assert_eq!(validators(&answered("\"r\u{e9}sum\u{e9}\"")).etag, None);
        assert_eq!(validators(&answer(304)), herald_core::Validators::default());
    }

    #[test]
    fn a_reading_takes_what_is_given_and_the_defaults_otherwise() {
        assert_eq!(
            Reading::of(None, None, None, PARSE_LIMIT),
            Reading {
                page: 30,
                pages: 4,
                remembered: 500,
                parse: 4 << 20,
            }
        );
        assert_eq!(
            Reading::of(
                NonZeroUsize::new(5),
                NonZeroUsize::new(9),
                Some(Size(1 << 20)),
                PARSE_LIMIT
            ),
            Reading {
                page: 5,
                pages: 4,
                remembered: 9,
                parse: 1 << 20,
            }
        );
    }

    #[test]
    fn a_reading_that_forgets_what_a_poll_reads_or_parses_too_much_is_refused() {
        let reading = |page, remembered, parse| Reading {
            page,
            pages: PAGES,
            remembered,
            parse,
        };
        assert_eq!(reading(30, 30, 16 << 20).check(4 << 20), Ok(()));
        assert_eq!(
            reading(30, 29, 4 << 20).check(4 << 20),
            Err("the cursor remembers 29 identities, fewer than the 30 one poll reads; make remembered at least page".to_owned())
        );
        assert_eq!(
            reading(30, 500, (16 << 20) + 1).check(4 << 20),
            Err("make parse at most \"16MiB\", four times its default".to_owned())
        );
        let paging = |pages| reading(30, 500, 4 << 20).paging(NonZeroUsize::new(pages));
        assert_eq!(paging(16).check(4 << 20), Ok(()));
        assert_eq!(paging(1).pages, 1);
        assert_eq!(reading(30, 500, 4 << 20).paging(None).pages, PAGES);
        assert_eq!(
            paging(17).check(4 << 20),
            Err("make pages at most 16, four times its default".to_owned())
        );
    }

    #[test]
    fn json_is_read_up_to_the_limit_and_refused_beyond_it() {
        assert_eq!(read::<Vec<u8>>("x", 3, b"[1]"), Ok(vec![1]));
        assert_eq!(
            read::<Vec<u8>>("x", 2, b"[1]"),
            Err(SourceError::TooLarge {
                what: "x",
                limit: 2
            })
        );
        assert!(matches!(
            read::<Vec<u8>>("x", 3, b"[1,"),
            Err(SourceError::Unreadable { what: "x", .. })
        ));
    }

    #[test]
    fn only_a_success_is_an_answer() {
        assert_eq!(answered("x", &answer(200)), Ok(()));
        assert_eq!(
            answered("x", &answer(404)),
            Err(SourceError::Answered {
                what: "x",
                status: 404
            })
        );
    }

    #[test]
    fn each_error_reads_as_a_sentence() {
        let errors: [(SourceError, &str); 6] = [
            (
                SourceError::TooLarge {
                    what: "x",
                    limit: 2,
                },
                "x is larger than the 2 bytes herald reads",
            ),
            (
                SourceError::Unreadable {
                    what: "x",
                    reason: "no".to_owned(),
                },
                "x could not be read: no",
            ),
            (
                SourceError::Invalid {
                    what: "x",
                    problem: Problem::NoTitle,
                },
                "x makes no event: the event has no title",
            ),
            (
                SourceError::Answered {
                    what: "x",
                    status: 500,
                },
                "x was answered with 500",
            ),
            (
                SourceError::Answered {
                    what: "x",
                    status: 404,
                },
                "x was answered with 404; check the names and ids the config gives",
            ),
            (
                SourceError::RateLimited {
                    reason: "x could not be read: the forge's rate limit was reached".to_owned(),
                },
                "x could not be read: the forge's rate limit was reached",
            ),
        ];
        for (error, sentence) in errors {
            assert_eq!(error.to_string(), sentence);
        }
    }

    #[test]
    fn an_error_tells_the_status_it_was_answered_with_and_a_rate_limit() {
        use herald_core::ReadFailure;

        let answered = SourceError::Answered {
            what: "x",
            status: 401,
        };
        assert_eq!((answered.reached(), answered.status()), (true, Some(401)));
        assert!(!answered.rate_limited());
        let limited = SourceError::RateLimited {
            reason: "slow".to_owned(),
        };
        assert_eq!((limited.status(), limited.rate_limited()), (None, true));
        let unread = SourceError::Unreadable {
            what: "x",
            reason: "no".to_owned(),
        };
        assert_eq!((unread.status(), unread.rate_limited()), (None, false));
    }
}
