//! A listing read back by a poll, a page at a time, until a page holds
//! what the poll before had read or the poll has read the most pages it
//! reads (ADR-0128), as Lunarlight's [`ReadBack`] weighs each page.

use std::fmt;

use herald_core::status;
use herald_ports::{Answering as _, Unread};
use jiff::Timestamp;
use lunarlight_http::{
    After, Cursor, DynHttp, Headers, ReadBack, Request, Response, Stamped, Validators,
};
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
    /// The field that holds it where `field` holds none.
    pub or: Option<&'static str>,
}

impl Stamp {
    /// Each item listed as an array, by its `field`.
    #[must_use]
    pub const fn listed(field: &'static str) -> Self {
        Self {
            within: &[],
            field,
            or: None,
        }
    }

    /// Each item listed under the keys of `within`, by its `field`.
    #[must_use]
    pub const fn under(within: &'static [&'static str], field: &'static str) -> Self {
        Self {
            within,
            field,
            or: None,
        }
    }

    /// The same, an item whose `field` holds no time dated by its `or`.
    #[must_use]
    pub const fn or(self, or: &'static str) -> Self {
        Self {
            or: Some(or),
            ..self
        }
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
        let time = |item: &Value, field: &str| {
            item.get(field)
                .and_then(Value::as_str)
                .and_then(|text| text.parse::<Timestamp>().ok())
        };
        Some(
            items
                .as_array()?
                .iter()
                .map(|item| {
                    time(item, self.field).or_else(|| self.or.and_then(|or| time(item, or)))
                })
                .collect(),
        )
    }
}

/// What one page of a listing lists, as a poll reading it back weighs it:
/// each item by when it was made or last changed, where the page says, or
/// by its name, where the listing writes no time.
///
/// Its `Debug` shows how many items it lists, and not their names.
#[derive(Clone, PartialEq, Eq)]
pub struct Held {
    items: Vec<Stamped>,
}

impl Held {
    /// The page `body`, as `stamp` dates its items, parsing no more than
    /// `parse` bytes; none where the page is no listing. herald tells the
    /// items apart by the identities of the events they make, so each is
    /// weighed by its time alone.
    #[must_use]
    pub fn dated((stamp, parse): (Stamp, usize), body: &[u8]) -> Option<Self> {
        let times = stamp.stamped(parse, body)?;
        Some(Self {
            items: times
                .into_iter()
                .map(|at| Stamped::new(String::new(), at))
                .collect(),
        })
    }

    /// A page listing the items `names`, which have no time.
    #[must_use]
    pub fn named<N: Into<String>>(names: impl IntoIterator<Item = N>) -> Self {
        Self {
            items: names
                .into_iter()
                .map(|name| Stamped::new(name, None))
                .collect(),
        }
    }

    /// How many items it lists.
    #[must_use]
    pub fn items(&self) -> usize {
        self.items.len()
    }

    /// When the newest item it lists was made or last changed, where one
    /// says.
    #[must_use]
    pub fn newest(&self) -> Option<Timestamp> {
        self.items.iter().filter_map(Stamped::at).max()
    }
}

impl fmt::Debug for Held {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Held")
            .field("items", &self.items.len())
            .finish()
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

/// What a poll reading a listing back knows of the poll before.
#[derive(Clone, Copy)]
pub enum Before<'s> {
    /// When the newest item it read was made or last changed, where it read
    /// one: a listing ordered by that time, the newest first, is read past
    /// its first page, to a page that holds an item made or changed before
    /// then. A first poll reads the first page alone.
    Dated(Option<Timestamp>),
    /// The same time, for a listing held to what changed at or after it,
    /// in whatever order it lists that: such a listing is read whole, to
    /// its end. A first poll reads the first page alone.
    Whole(Option<Timestamp>),
    /// Nothing that bounds the read: a listing in no order a poll can stop
    /// by, such as GitHub's tags by name, is read whole, every page up to
    /// the most, a first poll's too, its first page asked with no
    /// validators, as Lunarlight's `ReadBack::whole` reads one (ADR-0128).
    Every,
    /// Whether it read the listing at all, and which names it has `seen`:
    /// a listing by name is read past its first page, where it was read
    /// before, to a page that holds a name seen (ADR-0128 decisions 2 and 4).
    Named {
        /// Whether it read the listing.
        read: bool,
        /// Whether it has seen the item of a name.
        seen: &'s (dyn Fn(&str) -> bool + Sync),
    },
}

/// How far a poll reads a listing back: what it knows of the poll before,
/// and the most pages it reads.
#[derive(Clone, Copy)]
pub struct Reach<'s> {
    /// What it knows of the poll before.
    pub before: Before<'s>,
    /// The most pages it reads.
    pub pages: usize,
}

/// A read back of a listing by name, as herald reads its forges' tags.
struct ByName<'s> {
    read: bool,
    seen: &'s (dyn Fn(&str) -> bool + Sync),
    most: usize,
    pages: usize,
    cut: bool,
}

/// How each page a read back read is weighed.
enum Weighing<'s> {
    /// By Lunarlight's read back.
    Timed(Box<ReadBack>),
    /// By name.
    Named(ByName<'s>),
}

impl<'s> Weighing<'s> {
    /// The weighing of a read back as far as `reach` says.
    fn of(reach: Reach<'s>) -> Self {
        let marked = |mark| Cursor::new(Validators::none(), mark, Vec::new());
        match reach.before {
            Before::Dated(mark) | Before::Whole(mark @ None) => {
                Self::Timed(Box::new(ReadBack::new(marked(mark), reach.pages)))
            }
            Before::Whole(mark) => {
                Self::Timed(Box::new(ReadBack::whole(marked(mark), reach.pages)))
            }
            Before::Every => Self::Timed(Box::new(ReadBack::whole(marked(None), reach.pages))),
            Before::Named { read, seen } => Self::Named(ByName {
                read,
                seen,
                most: reach.pages.max(1),
                pages: 0,
                cut: false,
            }),
        }
    }

    /// Weighs the page `held` weighed, answered with `status`, and says
    /// whether to read the page after it.
    fn page(&mut self, status: u16, held: &Held) -> bool {
        match self {
            Self::Timed(read) => {
                let answer = Response {
                    status,
                    headers: Headers::new(),
                    body: None,
                    most: 0,
                };
                read.page(&answer, &held.items)
            }
            Self::Named(read) => {
                read.pages = read.pages.saturating_add(1);
                read.read && !held.items.iter().any(|item| (read.seen)(item.id()))
            }
        }
    }

    /// What to ask for after a page weighed as one to read past, which
    /// names `after`.
    fn onward(&mut self, after: After<Request>) -> Option<Request> {
        match self {
            Self::Timed(read) => read.onward(after),
            Self::Named(read) => match after {
                After::End => None,
                After::Page(request) if read.pages < read.most => Some(request),
                After::Page(_) | After::Unfollowed => {
                    read.cut = true;
                    None
                }
            },
        }
    }

    /// When the newest item the pages weighed list was made or last
    /// changed, where one says.
    fn newest(&self) -> Option<Timestamp> {
        match self {
            Self::Timed(read) => read.newest(),
            Self::Named(_) => None,
        }
    }

    /// Whether it stopped before it reached what the poll before had read.
    const fn cut(&self) -> bool {
        match self {
            Self::Timed(read) => read.cut(),
            Self::Named(read) => read.cut,
        }
    }
}

/// The pages of a listing a poll reads, `first` answered already through
/// `http` to the page asked for at its URL: while the last read, as `held`
/// weighs it, holds nothing the poll before had read, as `reach` says, and
/// `next`, given that page and the URL it was asked at, names a next page,
/// the next, up to `reach.pages` in all, each answer `answered` checks. A
/// page that is no success, or that `held` cannot weigh, ends the read, its
/// caller reading it as it reads the first. It is cut where it ends at
/// `reach.pages`, or at a next page herald does not ask for, before a page
/// held what the poll before had read, or where it is read whole, before
/// the listing's end.
///
/// # Errors
///
/// Where `next` cannot name the next page, or `answered` refuses an
/// answer.
pub async fn read<E: Send>(
    http: &(dyn DynHttp + '_),
    ((first, mut url), reach): ((Response, String), Reach<'_>),
    next: &(dyn Fn(Page<'_>, &Held, usize) -> Result<Next, E> + Sync),
    held: &(dyn Fn(&Response) -> Option<Held> + Sync),
    answered: &(dyn Fn(Result<Response, Unread>) -> Result<Response, E> + Sync),
) -> Result<Back, E> {
    let mut weighing = Weighing::of(reach);
    let mut read = Back::alone(first);
    loop {
        let page = read.later.last().unwrap_or(&read.first);
        if !page.succeeded() {
            break;
        }
        let Some(weighed) = held(page) else {
            break;
        };
        if !weighing.page(page.status, &weighed) {
            break;
        }
        let after = match next((page, &url), &weighed, read.later.len() + 2)? {
            Next::Asked(request) => After::Page(request),
            Next::Unasked => After::Unfollowed,
            Next::Ended => After::End,
        };
        let Some(asked) = weighing.onward(after) else {
            break;
        };
        url = asked.url.expose().to_string();
        let answer = answered(http.answer(asked).await)?;
        read.later.push(answer);
    }
    read.newest = weighing.newest();
    read.cut = weighing.cut();
    Ok(read)
}

#[cfg(test)]
mod tests;
