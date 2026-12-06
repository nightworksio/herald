//! A forge's listing read a page at a time, up to a bound; or read back by
//! a poll until it reaches what the poll before had read (ADR-0128).

use herald_core::{Event, Validators};
use herald_kinds::Unpolled;
use herald_ports::{DynHttp, Erased, Http as _, HttpError, Method, Request, Response, SecretText};
pub(crate) use herald_wire::back::{Back, Held, Next, Reach, Stamp};
use herald_wire::{Reading, answered};
use serde::de::DeserializeOwned;

use crate::forge::authorized;
use crate::limited::limited;
use crate::{Forge, Origin, Token};

/// What a listing was last asked under: its validators, and when the
/// newest item it listed was made or last changed.
pub(crate) type Before = (Option<Validators>, Option<jiff::Timestamp>);

/// The answers a forge refuses a listing with: no token, a token without
/// the permission, or nothing there as the token sees.
const REFUSED: [u16; 3] = [401, 403, 404];

/// The most items one page lists on `forge`: Forgejo and Gitea list at
/// most 50 by default.
pub(crate) const fn page(forge: Forge) -> usize {
    match forge {
        Forge::Forgejo => 50,
        Forge::GitHub | Forge::GitLab => 100,
    }
}

/// Each item of the listing `ask` makes the request for, given the query
/// that sizes and numbers a page, at most `most`, a page at a time through
/// `http`, read as `what`, with whether the listing was read whole: never
/// where it holds more than `most`; none where `forge` refuses it.
///
/// # Errors
///
/// Where a request could not be made or asked, the rate limit was reached,
/// or a page is not a listing.
pub(crate) async fn paged<T: DeserializeOwned>(
    http: &Erased<'_, dyn DynHttp + '_>,
    forge: Forge,
    ask: &(dyn Fn(&str) -> Result<Request, Unpolled> + Sync),
    (most, what): (usize, &'static str),
) -> Result<Option<(Vec<T>, bool)>, Unpolled> {
    let size = page(forge);
    let sized = match forge {
        Forge::Forgejo => "limit",
        Forge::GitHub | Forge::GitLab => "per_page",
    };
    let mut read = Vec::new();
    let mut ended = false;
    for number in 1..=most.div_ceil(size) {
        let request = ask(&format!("{sized}={size}&page={number}"))?;
        let answer = http.send(request).await.map_err(|_| {
            Unpolled::Unreachable(format!("the forge's {what} could not be reached"))
        })?;
        if let Some(limited) = limited(forge, what, &answer) {
            return Err(limited);
        }
        if REFUSED.contains(&answer.status) {
            return Ok(None);
        }
        answered(what, &answer).map_err(Unpolled::unreadable)?;
        let listed: Vec<T> = serde_json::from_slice(&answer.body).map_err(|_| {
            Unpolled::Unreadable(format!("the forge's {what} is not one herald reads"))
        })?;
        let more = match forge {
            Forge::Forgejo => !listed.is_empty(),
            Forge::GitHub | Forge::GitLab => listed.len() >= size,
        };
        read.extend(listed);
        if !more {
            ended = true;
            break;
        }
    }
    let whole = ended && read.len() <= most;
    read.truncate(most);
    Ok(Some((read, whole)))
}

/// The URL of the next page `answer`'s `Link` header names, where it names
/// one.
pub(crate) fn next_page(answer: &Response) -> Option<String> {
    let link = answer.header("link")?;
    link.split(',').find_map(|part| {
        let (url, params) = part.split_once(';')?;
        params
            .split(';')
            .any(|param| param.trim() == "rel=\"next\"")
            .then(|| {
                url.trim()
                    .trim_start_matches('<')
                    .trim_end_matches('>')
                    .to_owned()
            })
    })
}

/// The field GitHub, GitLab and Forgejo write when an item they list was
/// last changed.
pub(crate) const UPDATED_AT: &str = "updated_at";

/// How a REST listing's pages after the first are asked: on `forge`, each
/// one its `Link` header names only where it is under `api`, with `token`,
/// read as `what`; at most `reading.pages`, each of `reading.page` items.
#[derive(Clone, Copy)]
pub(crate) struct Further<'a> {
    pub(crate) forge: Forge,
    pub(crate) api: &'a str,
    pub(crate) token: Option<&'a Token>,
    pub(crate) what: &'a str,
    pub(crate) reading: Reading,
}

impl<'a> Further<'a> {
    /// The further pages of a listing of `origin`'s, read as `what`, with
    /// `token`.
    pub(crate) fn of(origin: &'a Origin, token: Option<&'a Token>, what: &'a str) -> Self {
        Self {
            forge: origin.forge(),
            api: origin.api(),
            token,
            what,
            reading: origin.reading(),
        }
    }

    /// The page after `page`, which `held` weighs: the one its `Link`
    /// header names, where it is under the API; or, where it names no link
    /// at all and lists a full page, the one `numbered` asks for by its
    /// number, `number`.
    fn next(
        &self,
        (page, held): (&Response, &Held),
        (number, numbered): (usize, &(dyn Fn(usize) -> Result<Request, Unpolled> + Sync)),
    ) -> Result<Next, Unpolled> {
        if let Some(url) = next_page(page) {
            if !url.starts_with(&format!("{}/", self.api)) {
                return Ok(Next::Unasked);
            }
            let request =
                Request::new(Method::Get, SecretText::plain(url)).at_most(self.reading.parse);
            return Ok(Next::Asked(authorized(self.forge, request, self.token)));
        }
        if page.header("link").is_none() && held.items >= self.reading.page {
            return numbered(number).map(Next::Asked);
        }
        Ok(Next::Ended)
    }
}

/// The pages of a listing a poll reads on `forge`, read as `what`, `first`
/// answered already through `http`, as [`herald_wire::back::read`] reads
/// them: an answer that could not be asked, or that says the forge's rate
/// limit was reached, fails the read.
///
/// # Errors
///
/// Where a further page could not be named or asked, or answered that the
/// forge's rate limit was reached.
pub(crate) async fn read_back(
    http: &Erased<'_, dyn DynHttp + '_>,
    (forge, what): (Forge, &str),
    (first, reach): (Response, Reach),
    next: &(dyn Fn(&Response, &Held, usize) -> Result<Next, Unpolled> + Sync),
    held: &(dyn Fn(&Response) -> Option<Held> + Sync),
) -> Result<Back, Unpolled> {
    let answered = |sent: Result<Response, HttpError>| -> Result<Response, Unpolled> {
        let answer = sent.map_err(Unpolled::unreachable)?;
        limited(forge, what, &answer).map_or(Ok(answer), Err)
    };
    herald_wire::back::read(http, (first, reach), next, held, &answered).await
}

/// The pages of a REST listing a poll reads, as [`read_back`] reads them,
/// `back` false on a source's first poll of it: each next page the one
/// `further` names after the last, `numbered` asking for one by its
/// number where the forge names no link.
///
/// # Errors
///
/// Where a further page could not be asked, or answered that the forge's
/// rate limit was reached.
pub(crate) async fn back(
    http: &Erased<'_, dyn DynHttp + '_>,
    further: Further<'_>,
    (first, back): (Response, bool),
    numbered: &(dyn Fn(usize) -> Result<Request, Unpolled> + Sync),
    held: &(dyn Fn(&Response) -> Option<Held> + Sync),
) -> Result<Back, Unpolled> {
    let next = |page: &Response, weighed: &Held, number: usize| {
        further.next((page, weighed), (number, numbered))
    };
    let reach = Reach {
        back,
        pages: further.reading.pages,
    };
    read_back(
        http,
        (further.forge, further.what),
        (first, reach),
        &next,
        held,
    )
    .await
}

/// `events`, each identity once, where it was first found: a listing read
/// back may list an item on two pages as it moves while the pages are
/// read.
pub(crate) fn once(events: Vec<Event>) -> Vec<Event> {
    let mut kept: Vec<Event> = Vec::with_capacity(events.len());
    for event in events {
        if !kept.iter().any(|held| held.identity() == event.identity()) {
            kept.push(event);
        }
    }
    kept
}

#[cfg(test)]
mod tests;
