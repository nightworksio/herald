//! A repository's issues, each announced as the `issue` signal.

use std::collections::BTreeMap;

use herald_core::{
    ACTION, AUTHOR, Attribute, BOT, Cursor, Draft, Event, ISSUE_LINK, Kind, LABELS, NUMBER, SIGNAL,
    STATE_REASON, Signal, Visibility,
};
use herald_kinds::Unpolled;
use herald_ports::{DynHttp, Erased};
use herald_wire::SourceError;
use jiff::Timestamp;

use crate::forge::Repository;
use crate::listing::Named;
use crate::options::{IssueAction, IssueChoice};
use crate::runs::Found;
use crate::{Forge, Origin, Token};

mod github;
mod gitlab;

/// An issue, as herald reads it from any forge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ForgeIssue {
    pub(crate) number: u64,
    pub(crate) action: IssueAction,
    pub(crate) title: String,
    pub(crate) author: Option<String>,
    pub(crate) bot: bool,
    pub(crate) state_reason: Option<String>,
    pub(crate) labels: Vec<String>,
    pub(crate) confidential: bool,
    pub(crate) url: String,
    pub(crate) occurred: Timestamp,
    pub(crate) updated: Option<Timestamp>,
}

impl ForgeIssue {
    /// Whether `choice` announces it.
    pub(crate) fn chosen(&self, choice: &IssueChoice) -> bool {
        choice.takes(
            (self.action, self.confidential),
            (self.author.as_deref(), &self.labels),
        )
    }

    /// The event it makes as an issue of `repository`, read as `what`,
    /// named on the host of the repository's page, or else of its own; seen
    /// as private where it is confidential.
    pub(crate) fn event(
        self,
        what: &'static str,
        repository: &Repository,
    ) -> Result<Event, SourceError> {
        let host = crate::wire::host_named(what, repository, &self.url)?;
        let acted = match self.action {
            IssueAction::Opened => self.action.name().to_owned(),
            action => format!("{}/{}", action.name(), self.occurred.as_second()),
        };
        let identity = format!("{host}/{}/issue/{}/{acted}", repository.id, self.number);
        let title = format!(
            "Issue #{} {}: {}",
            self.number,
            self.action.name(),
            self.title
        );
        let mut attributes = BTreeMap::from([
            (
                SIGNAL.to_owned(),
                Attribute::Text(Signal::Issue.name().to_owned()),
            ),
            (
                ACTION.to_owned(),
                Attribute::Text(self.action.name().to_owned()),
            ),
            (NUMBER.to_owned(), Attribute::Number(self.number.into())),
            (BOT.to_owned(), Attribute::Flag(self.bot)),
        ]);
        let labels = (!self.labels.is_empty()).then(|| self.labels.join(", "));
        for (name, value) in [
            (AUTHOR, self.author),
            (STATE_REASON, self.state_reason),
            (LABELS, labels),
        ] {
            if let Some(value) = value {
                attributes.insert(name.to_owned(), Attribute::Text(value));
            }
        }
        let draft = Draft {
            identity,
            kind: Kind::ISSUE,
            project: repository.name.clone(),
            title,
            body: String::new(),
            links: BTreeMap::from([(ISSUE_LINK.to_owned(), self.url)]),
            attributes,
            occurred: self.occurred,
        };
        let confidential = self.confidential;
        let event = Event::normalise(draft)
            .map(Event::at_fixed_time)
            .map_err(|problem| SourceError::Invalid { what, problem })?;
        Ok(if confidential {
            event.seen_as(Visibility::Private)
        } else {
            event
        })
    }
}

/// An issue's state, as a listing names it and a cursor keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    /// Open.
    Open,
    /// Closed.
    Closed,
}

impl State {
    /// Its name, as a cursor keeps it.
    const fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
        }
    }

    /// The state `name` names, as a cursor keeps it.
    fn named(name: &str) -> Option<Self> {
        [Self::Open, Self::Closed]
            .into_iter()
            .find(|state| state.name() == name)
    }

    /// The state of an issue a listing reads as `action`: open as its
    /// opening, closed as its closing.
    fn of(action: IssueAction) -> Self {
        if action == IssueAction::Opened {
            Self::Open
        } else {
            Self::Closed
        }
    }
}

/// The state each issue was in when a poll last listed it, the most
/// recently listed first, as a cursor keeps them under [`KEPT`] in its
/// `ids`, each as `<number>:<state>` (ADR-0126).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct States(Vec<(u64, State)>);

impl States {
    /// The states `cursor` keeps.
    pub(crate) fn kept(cursor: Option<&Cursor>) -> Self {
        Self(
            cursor
                .and_then(|cursor| cursor.ids.get(KEPT))
                .into_iter()
                .flatten()
                .filter_map(|kept| {
                    let (number, state) = kept.split_once(':')?;
                    Some((number.parse().ok()?, State::named(state)?))
                })
                .collect(),
        )
    }

    /// The state the issue `number` was last listed in, where it was.
    fn of(&self, number: u64) -> Option<State> {
        self.0
            .iter()
            .find(|(kept, _)| *kept == number)
            .map(|(_, state)| *state)
    }

    /// `issue`, as a listing reads it, made what it did since it was last
    /// listed: reopened where it is open and was listed closed, dated when
    /// it last changed; nothing where it is open and was listed open; and
    /// otherwise as the listing reads it.
    fn since(&self, issue: ForgeIssue) -> Option<ForgeIssue> {
        match (issue.action, self.of(issue.number)) {
            (IssueAction::Opened, Some(State::Open)) => None,
            (IssueAction::Opened, Some(State::Closed)) => Some(ForgeIssue {
                action: IssueAction::Reopened,
                occurred: issue.updated.unwrap_or(issue.occurred),
                ..issue
            }),
            _ => Some(issue),
        }
    }

    /// The states once `listed`, a listing's issues, are read: each of
    /// theirs in the listing's order, then those kept of the rest, `most`
    /// in all.
    fn after(&self, listed: &[ForgeIssue], most: usize) -> Self {
        let mut states: Vec<(u64, State)> = listed
            .iter()
            .map(|issue| (issue.number, State::of(issue.action)))
            .collect();
        states.extend(
            self.0
                .iter()
                .filter(|(number, _)| !listed.iter().any(|issue| issue.number == *number)),
        );
        states.truncate(most);
        Self(states)
    }

    /// Them as a cursor keeps them.
    fn written(&self) -> Vec<String> {
        self.0
            .iter()
            .map(|(number, state)| format!("{number}:{}", state.name()))
            .collect()
    }
}

/// What an issue's webhook delivery is read as on each forge.
pub(crate) const HOOKED: Named = Named {
    github: "GitHub's issue event",
    gitlab: "GitLab's issue event",
    forgejo: "Forgejo's issue event",
};

/// What a listing of issues is read as on each forge.
pub(crate) const LISTED: Named = Named {
    github: "GitHub's issues",
    gitlab: "GitLab's issues",
    forgejo: "Forgejo's issues",
};

/// What an issue's webhook delivery is read as on `forge`.
pub(crate) const fn hooked_what(forge: Forge) -> &'static str {
    HOOKED.on(forge)
}

/// Whether the event `name` on `forge` is of an issue.
pub(crate) fn hooked(forge: Forge, name: &str) -> bool {
    match forge {
        Forge::GitLab => name == gitlab::HOOK || name == gitlab::CONFIDENTIAL_HOOK,
        Forge::GitHub | Forge::Forgejo => name == github::HOOK,
    }
}

/// What an issue's webhook delivery names: the repository's full path,
/// and the issue's event where `choice` announces it.
#[derive(Debug)]
pub(crate) struct Delivered {
    pub(crate) path: String,
    pub(crate) event: Option<Event>,
}

/// What the issue delivery `payload` on `forge`, of the event named `name`,
/// names, its event where `choice` announces it.
///
/// # Errors
///
/// When the payload is not the issue event it is named, or its issue makes
/// no event.
pub(crate) fn delivered(
    forge: Forge,
    (name, payload): (&str, &[u8]),
    choice: &IssueChoice,
) -> Result<Delivered, SourceError> {
    let what = hooked_what(forge);
    let (path, repository, issue) = match forge {
        Forge::GitLab => gitlab::delivered(name, payload)?,
        Forge::GitHub | Forge::Forgejo => github::delivered(what, payload)?,
    };
    let event = issue
        .filter(|issue| issue.chosen(choice))
        .map(|issue| issue.event(what, &repository))
        .transpose()?;
    Ok(Delivered { path, event })
}

/// The issues in a listing `body` from `forge`, parsing no more than
/// `limit` bytes, GitHub's pull requests left out.
pub(crate) fn listed(
    forge: Forge,
    limit: usize,
    body: &[u8],
) -> Result<Vec<ForgeIssue>, SourceError> {
    match forge {
        Forge::GitLab => gitlab::listed(limit, body),
        Forge::GitHub | Forge::Forgejo => github::listed(LISTED.on(forge), limit, body),
    }
}

/// The name a poll keeps the validators of a repository's issue listing
/// under, and the state of each issue it lists.
pub(crate) const KEPT: &str = "issue";

/// A poll's listing of a repository's issues, with the state each issue
/// was in when the cursor it was asked since last listed it.
#[derive(Debug)]
pub(crate) struct Asked {
    listing: crate::listing::Asked,
    states: States,
}

impl Asked {
    /// Whether the listing changed since it was last read.
    pub(crate) fn changed(&self) -> bool {
        self.listing.changed()
    }
}

/// How a repository's issues are polled.
pub(crate) struct Asking<'a> {
    pub(crate) origin: &'a Origin,
    pub(crate) token: Option<&'a Token>,
    pub(crate) choice: &'a IssueChoice,
}

impl Asking<'_> {
    /// The listing of the issues since `cursor`, asked through `http`
    /// conditional on what `cursor` keeps, with its answer.
    pub(crate) async fn asked(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        cursor: Option<&Cursor>,
    ) -> Result<Asked, Unpolled> {
        let page = self.origin.reading().page;
        let since = cursor.and_then(|cursor| cursor.reached.get(KEPT).copied());
        let forge = self.origin.forge();
        let path = match forge {
            Forge::GitHub => github::listing_path(page, since),
            Forge::GitLab => gitlab::listing_path(page, self.choice.confidential, since),
            Forge::Forgejo => github::forgejo_listing_path(page, since),
        };
        let ordered = crate::listing::Ordered::Since {
            by_change: forge != Forge::Forgejo,
        };
        let listing = crate::listing::Asked::asked(
            http,
            (self.origin, self.token),
            (&path, LISTED.on(forge)),
            (cursor, KEPT),
            ordered,
        )
        .await?;
        Ok(Asked {
            listing,
            states: States::kept(cursor),
        })
    }

    /// What the issues of `repository` the listing `asked` found did since
    /// each was last listed, and the state of each to keep (ADR-0126).
    pub(crate) fn read(&self, asked: &Asked, repository: &Repository) -> Result<Found, Unpolled> {
        let forge = self.origin.forge();
        let what = LISTED.on(forge);
        let mut found = Found::default();
        let (kept, bodies) = asked.listing.bodies(what)?;
        let mut states = asked.states.clone();
        if !bodies.is_empty() {
            let reading = self.origin.reading();
            let mut issues: Vec<ForgeIssue> = Vec::new();
            for body in bodies {
                for issue in listed(forge, reading.parse, body).map_err(Unpolled::unreadable)? {
                    if !issues.iter().any(|held| held.number == issue.number) {
                        issues.push(issue);
                    }
                }
            }
            states = asked.states.after(&issues, reading.remembered);
            for issue in issues
                .into_iter()
                .filter_map(|issue| asked.states.since(issue))
                .filter(|issue| issue.chosen(self.choice))
            {
                found.events.push(
                    issue
                        .event(what, repository)
                        .map_err(Unpolled::unreadable)?,
                );
            }
        }
        found.listings.insert(KEPT.to_owned(), kept);
        if !states.0.is_empty() {
            found.ids.insert(KEPT.to_owned(), states.written());
        }
        Ok(asked.listing.reaching(found, KEPT))
    }
}

#[cfg(test)]
mod tests;
