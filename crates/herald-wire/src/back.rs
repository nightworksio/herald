//! A listing read back by a poll, a page at a time, until a page holds
//! what the poll before had read or the poll has read the most pages it
//! reads (ADR-0128).

use herald_core::status;
use herald_ports::{DynHttp, Erased, Http as _, HttpError, Request, Response};
use jiff::Timestamp;
use serde_json::Value;

/// Where a listing's page writes when each item it lists was made or last
/// changed: as `field` of each item, the items under the keys of `within`
/// in turn where the page wraps them in objects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    /// The keys the items are under, outermost first.
    pub within: &'static [&'static str],
    /// The field of each item that holds its time.
    pub field: &'static str,
}

impl Stamp {
    /// Each item listed as an array, by its `field`.
    #[must_use]
    pub const fn listed(field: &'static str) -> Self {
        Self { within: &[], field }
    }

    /// Each item listed under the keys of `within`, by its `field`.
    #[must_use]
    pub const fn under(within: &'static [&'static str], field: &'static str) -> Self {
        Self { within, field }
    }

    /// When each item `body` lists was made or last changed, where it says,
    /// parsing no more than `parse` bytes; none where it is no listing.
    fn stamped(self, parse: usize, body: &[u8]) -> Option<Vec<Option<Timestamp>>> {
        if body.len() > parse {
            return None;
        }
        let page: Value = serde_json::from_slice(body).ok()?;
        let items = self
            .within
            .iter()
            .try_fold(&page, |held, key| held.get(*key))?;
        Some(
            items
                .as_array()?
                .iter()
                .map(|item| {
                    item.get(self.field)
                        .and_then(Value::as_str)
                        .and_then(|text| text.parse::<Timestamp>().ok())
                })
                .collect(),
        )
    }
}

/// What one page of a listing holds, as a poll reading it back weighs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Held {
    /// How many items it lists.
    pub items: usize,
    /// Whether it lists an item older than any the poll before could have
    /// left unread.
    pub reached: bool,
    /// When the newest item it lists was made or last changed, where one
    /// says.
    pub newest: Option<Timestamp>,
}

impl Held {
    /// The page `body`, as `stamp` dates its items, parsing no more than
    /// `parse` bytes: an item made or last changed before `since`, when the
    /// newest item the poll before read was, is one it had read. One made at
    /// `since` itself may be one it had not, as a forge dates items to the
    /// second, so the page after it is read too. None where the page is no
    /// listing.
    #[must_use]
    pub fn dated(
        (stamp, parse): (Stamp, usize),
        body: &[u8],
        since: Option<Timestamp>,
    ) -> Option<Self> {
        let times = stamp.stamped(parse, body)?;
        Some(Self {
            items: times.len(),
            reached: since.is_some_and(|since| times.iter().flatten().any(|time| *time < since)),
            newest: times.iter().flatten().max().copied(),
        })
    }
}

/// One page of a listing as it was read: the answer, and the URL the page
/// was asked for at.
pub type Page<'p> = (&'p Response, &'p str);

/// The page after one a listing read, as that page names it.
#[derive(Debug)]
pub enum Next {
    /// This request asks for it.
    Asked(Request),
    /// There is one, which herald does not ask for, as it is not under the
    /// API's base.
    Unasked,
    /// There is none: the listing ends.
    Ended,
}

/// The pages of a listing one poll read: always its first, and each read
/// after it.
#[derive(Debug)]
pub struct Back {
    first: Response,
    later: Vec<Response>,
    /// When the newest item they list was made or last changed, where one
    /// says.
    pub newest: Option<Timestamp>,
    /// Whether it stopped at the most pages a poll reads, a next page left
    /// unread while the last read held nothing the poll before had read.
    pub cut: bool,
}

impl Back {
    /// The pages of a listing read as one page alone, `first`.
    #[must_use]
    pub const fn alone(first: Response) -> Self {
        Self {
            first,
            later: Vec::new(),
            newest: None,
            cut: false,
        }
    }

    /// The first page read.
    #[must_use]
    pub const fn first(&self) -> &Response {
        &self.first
    }

    /// Each page read after the first.
    #[must_use]
    pub fn later(&self) -> &[Response] {
        &self.later
    }

    /// Each page read, the first first.
    pub fn pages(&self) -> impl Iterator<Item = &Response> {
        std::iter::once(&self.first).chain(&self.later)
    }

    /// Whether the listing changed since it was last read: its first page
    /// is no answer that nothing did.
    #[must_use]
    pub fn changed(&self) -> bool {
        self.first.status != status::NOT_MODIFIED
    }
}

/// How far a poll reads a listing back: whether it reads past the first
/// page at all, which a source's first poll of the listing does not, and
/// the most pages it reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reach {
    /// Whether it reads past the first page.
    pub back: bool,
    /// The most pages it reads.
    pub pages: usize,
}

/// The pages of a listing a poll reads, `first` answered already through
/// `http` to the page asked for at its URL: where `reach` reads back, while
/// the last read, as `held` weighs it, holds nothing the poll before had
/// read and `next`, given that page and the URL it was asked at, names a
/// next page, the next, up to `reach.pages` in all, each answer `answered`
/// checks. A page that is no success, or that `held` cannot weigh, ends
/// the read, its caller reading it as it reads the first. It is cut where
/// it ends at `reach.pages`, or at a next page herald does not ask for,
/// before a page held what the poll before had read.
///
/// # Errors
///
/// Where `next` cannot name the next page, or `answered` refuses an
/// answer.
pub async fn read<E: Send>(
    http: &Erased<'_, dyn DynHttp + '_>,
    ((first, mut url), reach): ((Response, String), Reach),
    next: &(dyn Fn(Page<'_>, &Held, usize) -> Result<Next, E> + Sync),
    held: &(dyn Fn(&Response) -> Option<Held> + Sync),
    answered: &(dyn Fn(Result<Response, HttpError>) -> Result<Response, E> + Sync),
) -> Result<Back, E> {
    let mut read = Back::alone(first);
    loop {
        let page = read.later.last().unwrap_or(&read.first);
        if !(200..300).contains(&page.status) {
            break;
        }
        let Some(weighed) = held(page) else {
            break;
        };
        read.newest = read.newest.max(weighed.newest);
        if !reach.back || weighed.reached {
            break;
        }
        let pages = read.later.len() + 1;
        let asked = match next((page, &url), &weighed, pages + 1)? {
            Next::Ended => break,
            Next::Asked(request) if pages < reach.pages => request,
            Next::Asked(_) | Next::Unasked => {
                read.cut = true;
                break;
            }
        };
        url = asked.url.expose();
        let answer = answered(http.send(asked).await)?;
        read.later.push(answer);
    }
    Ok(read)
}

#[cfg(test)]
mod tests;
