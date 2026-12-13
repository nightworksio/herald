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
    /// The most identities one poll records of the listings that tell an
    /// item by its identity alone, which the cursor remembers each of
    /// (ADR-0128).
    pub listed: usize,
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
            listed: 0,
            parse: parse.map_or(default_parse, |parse| parse.0),
        }
    }

    /// The most identities one poll records of `listings` listings that
    /// tell an item by its identity alone, each read to its last page,
    /// and `beside` more (ADR-0128).
    #[must_use]
    pub const fn reach(&self, listings: usize, beside: usize) -> usize {
        listings
            .saturating_mul(self.pages)
            .saturating_mul(self.page)
            .saturating_add(beside)
    }

    /// It, recording at most `listed` identities a poll of listings that
    /// tell an item by its identity alone, and remembering at least as many
    /// where `remembered` names none (ADR-0128).
    #[must_use]
    pub fn listing(self, listed: usize, remembered: Option<NonZeroUsize>) -> Self {
        Self {
            listed,
            remembered: remembered.map_or(self.remembered.max(listed), NonZeroUsize::get),
            ..self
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

    /// It, its cursor fitted to at most `fitting` identities for
    /// `listings` listings told by identity alone and `beside` more, by
    /// lowering `pages` to 1 and then `page` where `unnamed` says each is
    /// unnamed, and `remembered` to the most of [`Reading::REMEMBERED`]
    /// that fits beside what a poll lists; with whether it lowered each,
    /// or nothing where it cannot fit (ADR-0042, ADR-0128).
    #[must_use]
    pub fn fitted(
        self,
        fitting: usize,
        (pages, page): (bool, bool),
        (listings, beside): (usize, usize),
    ) -> Option<(Self, [bool; 2])> {
        let mut fitted = self;
        let mut lowered = [false; 2];
        if fitted.reach(listings, beside) > fitting && pages {
            fitted.pages = 1;
            lowered[0] = true;
        }
        if fitted.reach(listings, beside) > fitting && page {
            fitted.page = fitting
                .saturating_sub(beside)
                .checked_div(listings.saturating_mul(fitted.pages))
                .filter(|page| *page > 0)?;
            lowered[1] = true;
        }
        let listed = fitted.reach(listings, beside);
        let remembered = listed.max(fitted.page).max(Self::REMEMBERED.min(fitting));
        (remembered <= fitting).then_some((
            Self {
                remembered,
                listed,
                ..fitted
            },
            lowered,
        ))
    }

    /// Whether the reading is sound for a source whose answers parse
    /// `default_parse` bytes by default.
    ///
    /// # Errors
    ///
    /// When the cursor remembers fewer identities than a poll reads, or
    /// than a poll records of listings that tell an item by its identity
    /// alone, so it could forget one it just read, `pages` passes four
    /// times its default, or `parse` passes four times its default.
    pub fn check(&self, default_parse: usize) -> Result<(), String> {
        if self.remembered < self.page {
            return Err(format!(
                "the cursor remembers {} identities, fewer than the {} one poll reads; make remembered at least page",
                self.remembered, self.page
            ));
        }
        if self.remembered < self.listed {
            return Err(format!(
                "the cursor remembers {} identities, fewer than the {} one poll may list of items told by their identity alone, which it would announce again once forgotten; make remembered at least {}, or remove it",
                self.remembered, self.listed, self.listed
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

/// The keys of a source's table that [`Reading::fitted`] lowered, or may
/// lower, where `lowered` marks each: `pages`, then `page`.
#[must_use]
pub const fn lowered(lowered: [bool; 2]) -> &'static [&'static str] {
    match lowered {
        [true, true] => &["pages", "page"],
        [true, false] => &["pages"],
        [false, true] => &["page"],
        [false, false] => &[],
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
                listed: 0,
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
                listed: 0,
                parse: 1 << 20,
            }
        );
    }

    #[test]
    fn a_reading_remembers_every_identity_a_poll_lists_of_items_told_by_identity_alone() {
        let reading = Reading::of(None, None, None, PARSE_LIMIT).paging(NonZeroUsize::new(16));
        assert_eq!(reading.reach(2, 100), 2 * 16 * 30 + 100);
        let derived = reading.listing(reading.reach(2, 100), None);
        assert_eq!((derived.remembered, derived.listed), (1060, 1060));
        assert_eq!(derived.check(PARSE_LIMIT), Ok(()));
        assert_eq!(reading.listing(10, None).remembered, 500);
        let named = reading.listing(1060, NonZeroUsize::new(1059));
        assert_eq!(
            named.check(PARSE_LIMIT),
            Err("the cursor remembers 1059 identities, fewer than the 1060 one poll may list of items told by their identity alone, which it would announce again once forgotten; make remembered at least 1060, or remove it".to_owned())
        );
        assert_eq!(
            reading
                .listing(1060, NonZeroUsize::new(1060))
                .check(PARSE_LIMIT),
            Ok(())
        );
    }

    #[test]
    fn a_reading_is_fitted_by_lowering_pages_then_page_where_each_is_unnamed() {
        let reading = Reading::of(None, None, None, PARSE_LIMIT).paging(NonZeroUsize::new(16));
        let fitted = |fitting, unnamed| reading.fitted(fitting, unnamed, (1, 10));
        let (roomy, lowered) = fitted(10_000, (true, true)).unwrap();
        assert_eq!(
            (roomy.pages, roomy.page, roomy.remembered, lowered),
            (16, 30, 500, [false, false])
        );
        let (paged, lowered) = fitted(100, (true, true)).unwrap();
        assert_eq!(
            (
                paged.pages,
                paged.page,
                paged.remembered,
                paged.listed,
                lowered
            ),
            (1, 30, 100, 40, [true, false])
        );
        let (small, lowered) = fitted(25, (true, true)).unwrap();
        assert_eq!(
            (
                small.pages,
                small.page,
                small.remembered,
                small.listed,
                lowered
            ),
            (1, 15, 25, 25, [true, true])
        );
        assert_eq!(
            fitted(100, (false, true)).map(|(fitted, _)| (fitted.pages, fitted.page)),
            Some((16, 5))
        );
        assert_eq!(fitted(100, (false, false)), None);
        assert_eq!(fitted(10, (true, true)), None);
        let lowering = |fitting| {
            fitted(fitting, (true, true))
                .map(|(fitted, lowered)| (fitted.pages, fitted.page, lowered))
        };
        assert_eq!(lowering(490), Some((16, 30, [false, false])));
        assert_eq!(lowering(40), Some((1, 30, [true, false])));
        assert_eq!(
            lowered_keys(),
            [&["pages", "page"][..], &["pages"], &["page"], &[]]
        );
    }

    fn lowered_keys() -> [&'static [&'static str]; 4] {
        [
            lowered([true, true]),
            lowered([true, false]),
            lowered([false, true]),
            lowered([false, false]),
        ]
    }

    #[test]
    fn a_reading_that_forgets_what_a_poll_reads_or_parses_too_much_is_refused() {
        let reading = |page, remembered, parse| Reading {
            page,
            pages: PAGES,
            remembered,
            listed: 0,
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
