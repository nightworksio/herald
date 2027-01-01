//! A view's advisories overview: each repository's open security alerts,
//! read from its own listings or its owner's, and each listing that could
//! not be read named with the permission it needs (ADR-0067).

use herald_core::{Advisories, Advisory, Unread, Visibility, status};
use herald_kinds::Unpolled;
use herald_ports::Answering as _;
use lunarlight_forge::{
    Alert, AlertState, AlertTool, Error, Flow as _, Kind, Limits, List, Severity, Which,
};
use lunarlight_http::DynHttp;
use lunarlight_secret::SecretText;
use serde_json::json;

use crate::alerts::{ForgeAlert, OPENED, Scanner, opened, opened_query};
use crate::asked::{paged, polled, refusable, unasked};
use crate::forge::{OWNER, whole};
use crate::options::{AlertAction, Tool};
use crate::paging::{NextPage, next_page};
use crate::{Forge, Origin, Token};

/// The most alerts one page of a listing asks for.
const ADVISORY_PAGE: usize = 100;

/// Why a GitHub repository's alerts of one scanner could not be read where
/// it refused.
pub const GITHUB_REFUSED: &str = "the token may not read them, or the scanner is off for the repository: a GitHub App or fine-grained token needs Dependabot alerts, Code scanning alerts and Secret scanning alerts: read; a classic token security_events, and repo for a private repository";

/// Why a GitHub organization's alerts of one scanner could not be read
/// where it refused.
pub const GITHUB_ORGANIZATION_REFUSED: &str = "the token may not read the organization's alerts: it must act for an organization owner or security manager, a GitHub App or fine-grained token with Dependabot alerts, Code scanning alerts and Secret scanning alerts: read; a classic token with security_events and read:org";

/// Why a GitHub listing of alerts could not be read where the forge found
/// none.
pub const GITHUB_UNSEEN: &str = "the forge found no such listing: the token may not see the repository or organization, or the scanner is not set up for it";

/// Why a GitLab project's or group's vulnerabilities could not be read.
pub const GITLAB_REFUSED: &str = "the token may not read its vulnerabilities: it needs read_api and the Security Manager, Developer, Maintainer or Owner role, on GitLab Ultimate";

/// Why a Forgejo repository's or owner's advisories are unread.
pub const FORGEJO_UNRAISED: &str = "Forgejo raises no security alerts";

/// Whose listing of alerts is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holder<'a> {
    /// A repository's, at its full path.
    Repository(&'a str),
    /// An organization's or group's, by its name or path.
    Owner(&'a str),
}

impl Holder<'_> {
    /// The path it is named by.
    const fn path(&self) -> &str {
        match self {
            Self::Repository(path) | Self::Owner(path) => path,
        }
    }
}

/// What reads a listing of alerts: the forge's API, how much one answer
/// parses, and the token.
pub(crate) struct Reader<'a> {
    pub(crate) origin: &'a Origin,
    pub(crate) token: Option<&'a Token>,
}

/// What finds the member an owner's listing names by its full path.
type Member<'m> = &'m (dyn Fn(&str) -> Option<String> + Sync);

/// Where a listing stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cut {
    /// At its end: every open alert of it was read.
    Whole,
    /// Past the most wanted: an advisory of a repository read was left out.
    Held,
    /// At its last page read, `pages`, with more pages it did not read.
    Short {
        /// The pages read.
        pages: usize,
    },
}

/// One listing's advisories, and where it stopped.
type Paged = (Vec<Advisory>, Cut);

/// Where a listing of `holder` that kept `kept` advisories, at most `left`
/// wanted, stops before its end, after its page `page` of at most `pages`,
/// a next page to be read where `next` says: none while it reads on or
/// where it ends, which its caller tells by the next page it lacks. Only
/// advisories of a repository it keeps count, so another repository's
/// alerts never cut one short; an owner's listing past its pages stops
/// short, never saying an advisory was left out where it cannot know.
const fn stops(
    holder: Holder<'_>,
    (kept, left): (usize, usize),
    (page, pages): (usize, usize),
    next: bool,
) -> Option<Cut> {
    let whole = matches!(holder, Holder::Repository(_));
    if kept > left || (whole && next && kept == left) {
        Some(Cut::Held)
    } else if next && page >= pages {
        Some(Cut::Short { pages: page })
    } else {
        None
    }
}

/// What a section calls an alert that is open, and that nobody confirmed.
const OPEN: &str = "open";

/// Whether `error` says GitLab would not list vulnerabilities: to a token
/// that may not read them, or on an instance whose GraphQL API has none.
fn refuses(error: &Error) -> bool {
    matches!(
        error.reason(),
        Kind::Unauthorized | Kind::Forbidden | Kind::Declined
    )
}

/// `alert`, one of GitLab's, as a section shows it, of the project at
/// `repository`: a secret's type alone, never its severity, path or what it
/// found.
fn advisory(alert: ForgeAlert, repository: String) -> Advisory {
    let secret = alert.tool == Tool::SecretScanning;
    Advisory {
        repository,
        tool: alert.tool.name().to_owned(),
        severity: alert
            .severity
            .filter(|_| !secret)
            .map(|severity| severity.name().to_owned()),
        summary: alert.summary,
        state: match alert.action {
            AlertAction::Confirmed => "confirmed",
            _ => OPEN,
        }
        .to_owned(),
        url: alert.url,
        opened: alert.occurred,
    }
}

/// `alert`, which a GitHub `scanner` raised, as a section shows it, of the
/// repository at `repository`: a secret's type alone, never its path or what
/// it found.
fn scanned(scanner: Scanner, alert: &Alert, repository: String) -> Advisory {
    Advisory {
        repository,
        tool: scanner.tool().name().to_owned(),
        severity: alert
            .severity()
            .map(|severity| Severity::name(severity).to_owned()),
        summary: alert.summary().map(ToOwned::to_owned),
        state: OPEN.to_owned(),
        url: alert.url().to_owned(),
        opened: alert.created(),
    }
}

/// The tool whose alerts Lunarlight lists for a GitHub `scanner`.
const fn raised_by(scanner: Scanner) -> AlertTool {
    match scanner {
        Scanner::CodeScanning => AlertTool::CodeScanning,
        Scanner::Dependabot => AlertTool::DependencyScanning,
        Scanner::SecretScanning => AlertTool::SecretScanning,
    }
}

impl Reader<'_> {
    /// `scanner`'s open alerts of `holder` on GitHub, read a page at a time,
    /// a secret's value left out of the answer (ADR-0067).
    fn alerts(&self, scanner: Scanner, holder: Holder<'_>) -> Result<List<Alert>, Unpolled> {
        let (tool, what) = (Some(raised_by(scanner)), scanner.listed_what());
        let listing = match holder {
            Holder::Repository(_) => self
                .origin
                .paged(self.token, ADVISORY_PAGE)?
                .alerts(tool, Which::Open),
            Holder::Owner(owner) => {
                whole(owner, OWNER)?;
                self.origin
                    .reached(self.token, self.origin.one_page(ADVISORY_PAGE))
                    .and_then(|api| api.organization(owner)?.alerts(tool, Which::Open))
            }
        };
        polled(what, listing)
    }

    /// `scanner`'s open advisories of `holder` that `kept` names a
    /// repository of, at most `left`, each page after the first asked
    /// where the last names it under the API; or why the forge would not
    /// list them.
    async fn github(
        &self,
        http: &(dyn DynHttp + '_),
        (scanner, holder, kept): (Scanner, Holder<'_>, Kept<'_>),
        left: usize,
    ) -> Result<Result<Paged, String>, Unpolled> {
        let what = scanner.listed_what();
        let mut list = self.alerts(scanner, holder)?;
        let mut request = list.start();
        let under = format!("{}/", self.origin.api());
        let mut alerts = Vec::new();
        let pages = left.div_ceil(ADVISORY_PAGE);
        let mut page = 0;
        loop {
            page += 1;
            let url = request.url.expose().to_string();
            let answer = http.answer(request).await.map_err(Unpolled::unreachable)?;
            let next = next_page(&answer, &url);
            let listed = match refusable(paged(what, &mut list, answer))? {
                Ok(listed) => listed,
                Err(status) => {
                    let reason = match (status, holder) {
                        (status::NOT_FOUND, _) => GITHUB_UNSEEN,
                        (_, Holder::Repository(_)) => GITHUB_REFUSED,
                        (_, Holder::Owner(_)) => GITHUB_ORGANIZATION_REFUSED,
                    };
                    return Ok(Err(format!("{what}: {reason}")));
                }
            };
            alerts.extend(
                listed
                    .items()
                    .iter()
                    .filter(|alert| alert.state() == AlertState::Open)
                    .filter_map(|alert| Some(scanned(scanner, alert, kept(alert.repository())?))),
            );
            let followed = match next {
                Some(NextPage::At(ref next)) if next.starts_with(&under) => Some(next.clone()),
                _ => None,
            };
            let elsewhere = next.is_some() && followed.is_none();
            let most = if elsewhere { page } else { pages };
            if let Some(cut) = stops(holder, (alerts.len(), left), (page, most), next.is_some()) {
                alerts.truncate(left);
                return Ok(Ok((alerts, cut)));
            }
            let Some(next) = followed else {
                return Ok(Ok((alerts, Cut::Whole)));
            };
            request = list.start();
            request.url = SecretText::plain(next);
        }
    }

    /// GitLab's open vulnerabilities of `holder` that `kept` names a
    /// repository of, at most `left`; or why the forge would not list them.
    async fn gitlab(
        &self,
        http: &(dyn DynHttp + '_),
        (holder, kept): (Holder<'_>, Kept<'_>),
        left: usize,
    ) -> Result<Result<Paged, String>, Unpolled> {
        let limits = Limits::new().answer(self.origin.reading().parse);
        let query = opened_query(matches!(holder, Holder::Owner(_)));
        let mut after: Option<String> = None;
        let mut alerts = Vec::new();
        let pages = left.div_ceil(ADVISORY_PAGE);
        let mut page = 0;
        loop {
            page += 1;
            let variables = json!({ "path": holder.path(), "page": ADVISORY_PAGE, "after": after });
            let asked = self.origin.reached(self.token, limits);
            let data = match crate::graphql::answered(http, asked, (&query, &variables)).await {
                Ok(data) => data,
                Err(error) if refuses(&error) => return Ok(Err(GITLAB_REFUSED.to_owned())),
                Err(error) => return Err(unasked(OPENED, &error).into()),
            };
            let Some((found, next)) = opened(data).map_err(Unpolled::unreadable)? else {
                return Ok(Err(GITLAB_REFUSED.to_owned()));
            };
            alerts.extend(found.into_iter().filter_map(|alert| {
                let repository = kept(alert.repository.as_deref())?;
                Some(advisory(alert, repository))
            }));
            if let Some(cut) = stops(holder, (alerts.len(), left), (page, pages), next.is_some()) {
                alerts.truncate(left);
                return Ok(Ok((alerts, cut)));
            }
            let Some(next) = next else {
                return Ok(Ok((alerts, Cut::Whole)));
            };
            after = Some(next);
        }
    }

    /// The open advisories of `holder`, at most `most`, at `at`: on an
    /// owner, only those of a repository `member` finds, named by its
    /// path; each listing that could not be read named in `unread`.
    pub(crate) async fn read(
        &self,
        http: &(dyn DynHttp + '_),
        (holder, member): (Holder<'_>, Member<'_>),
        (most, at): (usize, jiff::Timestamp),
    ) -> Result<Advisories, Unpolled> {
        let mut found = Advisories::none(at);
        let unread = |reason: String| Unread {
            repository: holder.path().to_owned(),
            visibility: Visibility::Private,
            reason,
        };
        let listings: Vec<Option<Scanner>> = match self.origin.forge() {
            Forge::GitHub => Scanner::ALL.into_iter().map(Some).collect(),
            Forge::GitLab => vec![None],
            Forge::Forgejo => {
                found.unread.push(unread(FORGEJO_UNRAISED.to_owned()));
                return Ok(found);
            }
        };
        let kept = |named: Option<&str>| match holder {
            Holder::Repository(path) => Some(path.to_owned()),
            Holder::Owner(_) => member(named?),
        };
        for scanner in listings {
            let left = most.saturating_sub(found.open.len());
            if left == 0 {
                found.more = true;
                break;
            }
            let read = match scanner {
                Some(scanner) => self.github(http, (scanner, holder, &kept), left).await?,
                None => self.gitlab(http, (holder, &kept), left).await?,
            };
            let what = scanner.map_or(OPENED, Scanner::listed_what);
            match read {
                Ok((advisories, cut)) => {
                    found.open.extend(advisories);
                    match (cut, holder) {
                        (Cut::Whole, _) => {}
                        (Cut::Held, _) | (Cut::Short { .. }, Holder::Repository(_)) => {
                            found.more = true;
                        }
                        (Cut::Short { pages }, Holder::Owner(_)) => {
                            found.unread.push(unread(short(what, pages)));
                        }
                    }
                }
                Err(reason) => found.unread.push(unread(reason)),
            }
        }
        Ok(found)
    }
}

/// Why the rest of an owner's listing `what` was not read after `pages`
/// pages: it may hold advisories of the repositories the view holds.
fn short(what: &str, pages: usize) -> String {
    format!(
        "{what}: only its first {pages} pages were read, as most_advisories bounds the cost, so later pages may hold more of the repositories the view holds"
    )
}

/// The path of the repository an alert a listing names one of is kept as an
/// advisory of: the repository a repository's listing is, or the member an
/// owner's names.
type Kept<'k> = &'k (dyn Fn(Option<&str>) -> Option<String> + Sync);

#[cfg(test)]
mod tests;
