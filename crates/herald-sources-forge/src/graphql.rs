//! An owner's members polled together through GitHub's or GitLab's
//! GraphQL API: one request asks each member's newest releases (and on
//! GitHub its tags), and a second asks in full only the members holding
//! one their cursor has not seen (ADR-0030, ADR-0031, ADR-0037).

use std::collections::BTreeMap;

use herald_core::{Address, Cursor, Event, Identity, Listed, Polled, Signal};
use herald_kinds::Unpolled;
use herald_wire::SourceError;
use lunarlight_forge::{
    Api, Batch, Error, Fields, Kind, Limits, Member, Release, Tag, Watched, run,
};
use lunarlight_http::{DynHttp, Method, Request};
use lunarlight_secret::SecretText;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::asked::{at, unasked};
use crate::forge::Repository;
use crate::wire::{tag_event, unpublished};
use crate::{Forge, Signals, Token};

/// What `forge`'s GraphQL answers are called.
const fn what(forge: Forge) -> &'static str {
    match forge {
        Forge::GitLab => "GitLab's GraphQL answer",
        Forge::GitHub | Forge::Forgejo => "GitHub's GraphQL answer",
    }
}

/// The GraphQL endpoint `options` name for `forge`, or the one beside its
/// REST API where they name none.
pub(crate) fn graphql_of(forge: Forge, options: &crate::SourceOptions) -> String {
    options.graphql.clone().unwrap_or_else(|| {
        let api = crate::forge::api_of(forge, options);
        if forge == Forge::GitLab {
            crate::gitlab::graphql(&api)
        } else {
            herald_wire::github::graphql(&api)
        }
    })
}

/// The query `body` posted as JSON to `endpoint`, reading at most `parse`
/// bytes: sent again where it failed in a way that may pass, as asking it
/// again changes nothing (ADR-0125).
pub(crate) fn queried(endpoint: &str, body: &Value, parse: usize) -> Request {
    posted(endpoint, body, parse).repeatable()
}

/// `body` posted as JSON to `endpoint`, reading at most `parse` bytes.
pub(crate) fn posted(endpoint: &str, body: &Value, parse: usize) -> Request {
    sent(Method::Post, endpoint, body, parse)
}

/// `body` sent as JSON to `endpoint` with `method`, reading at most `parse`
/// bytes.
pub(crate) fn sent(method: Method, endpoint: &str, body: &Value, parse: usize) -> Request {
    Request::new(method, SecretText::plain(endpoint.to_owned()))
        .header("Content-Type", SecretText::plain(herald_core::media::JSON))
        .body(body.to_string())
        .at_most(parse)
}

/// The data the GraphQL API of `asked` answers herald's own `query` with,
/// asked with `variables` through `http`, whatever errors it lists beside
/// it.
pub(crate) async fn answered(
    http: &(dyn DynHttp + '_),
    asked: Result<Api, Error>,
    (query, variables): (&str, &Value),
) -> Result<Value, Error> {
    let answered = run(asked?.graphql(query, variables), http).await?;
    Ok(answered.into_data().unwrap_or_default())
}

/// `data`, which a GraphQL API answered of `what`, read as what its query
/// asks for.
pub(crate) fn read<T: DeserializeOwned>(what: &'static str, data: Value) -> Result<T, SourceError> {
    serde_json::from_value(data).map_err(|_| SourceError::Unreadable {
        what,
        reason: Kind::Malformed.to_string(),
    })
}

/// A member's repository as a batch read it: what `signals` take of it, as
/// a batch asks every member alike.
struct Answered<'a> {
    watched: &'a Watched,
    signals: &'a Signals,
}

impl Answered<'_> {
    fn id(&self) -> u64 {
        self.watched.id()
    }

    fn releases(&self) -> &[Release] {
        if self.signals.takes(Signal::Release) {
            self.watched.releases()
        } else {
            &[]
        }
    }

    fn tags(&self) -> &[Tag] {
        if self.signals.takes(Signal::Tag) {
            self.watched.tags()
        } else {
            &[]
        }
    }

    /// The host of the repository's page, where the forge names one.
    fn host(&self) -> Option<String> {
        self.watched
            .url()
            .and_then(Address::parse)
            .map(|address| address.host().to_owned())
    }
}

/// The identity of `release`, one of the repository `id`, as an event of it
/// names it, where it is published.
fn identity(id: u64, release: &Release) -> Option<Identity> {
    let host = Address::parse(release.url())?;
    (!unpublished(release)).then(|| crate::wire::identity(host.host(), id, release.tag()))
}

/// Whether `answered` holds a published release or a tag `cursor` has not
/// seen, or a release of a version it has seen only as a tag.
fn unseen(answered: &Answered<'_>, cursor: Option<&Cursor>) -> bool {
    let Some(cursor) = cursor else {
        return true;
    };
    let host = answered.host();
    let released = answered
        .releases()
        .iter()
        .filter_map(|release| identity(answered.id(), release))
        .any(|identity| !cursor.seen.contains(&identity) || cursor.tagged.contains(&identity));
    released
        || answered.tags().iter().any(|tag| {
            host.as_deref().is_some_and(|host| {
                !cursor
                    .seen
                    .contains(&crate::wire::identity(host, answered.id(), tag.name()))
            })
        })
}

/// Whether `answered` lists a full page, `page` long, of releases or of
/// tags `cursor` has polled before, none of which it has seen: what stands
/// past it is left unread (ADR-0128).
fn short(answered: &Answered<'_>, cursor: Option<&Cursor>, page: usize) -> bool {
    let Some(cursor) = cursor else {
        return false;
    };
    let releases = answered.releases();
    let releases_cut = cursor.polled.contains(&Signal::Release)
        && releases.len() >= page
        && !releases
            .iter()
            .filter_map(|release| identity(answered.id(), release))
            .any(|identity| cursor.seen.contains(&identity));
    let tags = answered.tags();
    let tags_cut = cursor.polled.contains(&Signal::Tag)
        && tags.len() >= page
        && answered.host().is_some_and(|host| {
            !tags.iter().any(|tag| {
                cursor
                    .seen
                    .contains(&crate::wire::identity(&host, answered.id(), tag.name()))
            })
        });
    releases_cut || tags_cut
}

/// Whether a Release `answered` holds of `member` is one `cursor` watches whose name or notes changed.
fn edited(
    (member, forge): (&Listed, Forge),
    answered: &Answered<'_>,
    cursor: Option<&Cursor>,
) -> bool {
    cursor.is_some_and(|cursor| {
        polled((member, forge), answered)
            .is_ok_and(|polled| polled.events.iter().any(|event| cursor.edited(event)))
    })
}

/// The releases and tags `answered` holds of the member `member`, as
/// events, newest first, each pre-release told as its signals say; a tag
/// sharing its identity with a release is the release's.
fn polled((member, forge): (&Listed, Forge), answered: &Answered<'_>) -> Result<Polled, Unpolled> {
    let what = what(forge);
    let repository = Repository {
        id: answered.id(),
        name: member.name.clone(),
        page: answered.watched.url().map(ToOwned::to_owned),
    };
    let rule = answered.signals.prerelease;
    let mut events = answered
        .releases()
        .iter()
        .filter_map(|release| {
            forge
                .announced((what, &repository), release, rule)
                .transpose()
        })
        .collect::<Result<Vec<Event>, SourceError>>()
        .map_err(Unpolled::unreadable)?;
    let tags = answered.tags();
    if let (Some(host), Some(page)) = (answered.host(), &repository.page) {
        for tag in tags {
            let identity = crate::wire::identity(&host, repository.id, tag.name());
            if events.iter().any(|event| event.identity() == &identity) {
                continue;
            }
            let url = Forge::GitHub.tag_page(page, tag.name());
            events.push(
                tag_event(what, &repository, (tag.clone().into(), url), rule)
                    .map_err(Unpolled::unreadable)?,
            );
        }
    } else if !tags.is_empty() {
        return Err(Unpolled::Unreadable(format!(
            "{what} names no web page of {}, which its tags are announced by",
            member.path
        )));
    }
    events.sort_by_key(|event| std::cmp::Reverse(event.occurred()));
    Ok(Polled {
        events,
        ..Polled::default()
    })
}

/// Where and how a batch asks a forge's GraphQL API.
pub(crate) struct Asking<'a> {
    pub(crate) forge: Forge,
    pub(crate) api: &'a str,
    pub(crate) endpoint: &'a str,
    pub(crate) token: Option<&'a Token>,
    pub(crate) page: usize,
    pub(crate) parse: usize,
    pub(crate) watched: usize,
}

/// What each of `members`, each with its cursor and signals, answers
/// through `http`, in order: nothing for one whose newest releases and
/// tags its cursor has seen, and its releases and tags in full for the
/// rest, asked together in one second request, cut where a full page of
/// them holds none its cursor has seen (ADR-0128).
pub(crate) async fn polled_together(
    http: &(dyn DynHttp + '_),
    asking: &Asking<'_>,
    members: &[(&Listed, Option<&Cursor>, Signals)],
) -> Vec<Result<Option<Polled>, Unpolled>> {
    let listed: Vec<(&Listed, &Signals)> = members
        .iter()
        .map(|(member, _, signals)| (*member, signals))
        .collect();
    let first = if asking.watched > 0 {
        Fields::Full
    } else {
        Fields::Light
    };
    let tagged = match ask(http, asking, &listed, first).await {
        Ok(tagged) => tagged,
        Err(unpolled) => return members.iter().map(|_| Err(unpolled.clone())).collect(),
    };
    let wanted: Vec<usize> = tagged
        .iter()
        .zip(members)
        .enumerate()
        .filter(|(_, (answered, (member, cursor, signals)))| {
            answered.as_ref().is_ok_and(|watched| {
                let answered = Answered { watched, signals };
                unseen(&answered, *cursor)
                    || (asking.watched > 0 && edited((member, asking.forge), &answered, *cursor))
            })
        })
        .map(|(index, _)| index)
        .collect();
    let mut full: BTreeMap<usize, Result<Watched, Unpolled>> = BTreeMap::new();
    if !wanted.is_empty() {
        let asked: Vec<(&Listed, &Signals)> = listed
            .iter()
            .enumerate()
            .filter(|(index, _)| wanted.contains(index))
            .map(|(_, member)| *member)
            .collect();
        let answered = match ask(http, asking, &asked, Fields::Full).await {
            Ok(answered) => answered,
            Err(unpolled) => wanted.iter().map(|_| Err(unpolled.clone())).collect(),
        };
        full.extend(wanted.iter().copied().zip(answered));
    }
    tagged
        .into_iter()
        .zip(members)
        .enumerate()
        .map(|(index, (answered, (member, cursor, signals)))| {
            match (answered, full.remove(&index)) {
                (Err(unpolled), _) => Err(unpolled),
                (Ok(_), None) => Ok(None),
                (Ok(_), Some(watched)) => watched.and_then(|watched| {
                    let answered = Answered {
                        watched: &watched,
                        signals,
                    };
                    let cut = short(&answered, *cursor, asking.page);
                    polled((*member, asking.forge), &answered).map(|polled| {
                        Some(Polled {
                            watched: asking.watched,
                            cut,
                            ..polled
                        })
                    })
                }),
            }
        })
        .collect()
}

/// The batch asking `members` for their newest releases and tags, as some
/// of them take them, each with `fields`.
fn batch(
    asking: &Asking<'_>,
    members: &[(&Listed, &Signals)],
    fields: Fields,
) -> Result<Batch, Error> {
    let named: Vec<Member<'_>> = members
        .iter()
        .map(|(member, _)| match asking.forge {
            Forge::GitLab => Member::Project(member.id.parse().unwrap_or_default()),
            Forge::GitHub | Forge::Forgejo => Member::Path(&member.path),
        })
        .collect();
    let newest = |signal: Signal| {
        if members.iter().any(|(_, signals)| signals.takes(signal)) {
            asking.page
        } else {
            0
        }
    };
    let limits = Limits::new().answer(asking.parse);
    let batch = at(asking.forge, asking.api, asking.token, limits)?
        .graphql_at(asking.endpoint)?
        .batch(&named)?
        .releases(newest(Signal::Release))?
        .fields(fields);
    match asking.forge {
        Forge::GitLab => Ok(batch),
        Forge::GitHub | Forge::Forgejo => batch.tags(newest(Signal::Tag)),
    }
}

/// Each of `members`' newest releases and tags with `fields`, asked in one
/// request through `http`, in order: one the forge refuses, or names no
/// repository for, fails alone.
async fn ask(
    http: &(dyn DynHttp + '_),
    asking: &Asking<'_>,
    members: &[(&Listed, &Signals)],
    fields: Fields,
) -> Result<Vec<Result<Watched, Unpolled>>, Unpolled> {
    let what = what(asking.forge);
    let refused = |error: Error| Unpolled::from(unasked(what, &error));
    let found = run(batch(asking, members, fields).map_err(refused)?, http)
        .await
        .map_err(refused)?;
    Ok(found
        .into_iter()
        .zip(members)
        .enumerate()
        .map(|(index, (found, (member, _)))| match found {
            Ok(Some(watched)) => Ok(watched),
            Ok(None) => Err(Unpolled::Unreadable(format!(
                "{what} names no repository for member {index}; the token may not reach it"
            ))),
            Err(refusal) => Err(Unpolled::Unreadable(format!(
                "{what} refuses {}: {}",
                member.path,
                refusal
                    .message()
                    .map_or("it did not say why", |said| said.as_str())
            ))),
        })
        .collect())
}

#[cfg(test)]
mod tests;
