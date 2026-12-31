//! A forge's webhook delivery of a release, a tag, a package or an owner's
//! repositories, read by Lunarlight, and what it asks herald to announce
//! (ADR-0149).

use herald_core::{Delivered, Event, PrereleaseRule, Selection, Signal};
use herald_kinds::Hooked;
use herald_wire::{PARSE_LIMIT, SourceError};
use lunarlight_forge::{Delivery, EventLimits, ReleaseAction, ReleaseEvent, RepositoryInfo};
use lunarlight_http::Headers;

use crate::described::seen_by;
use crate::forge::UNSELECTED;
use crate::options::Signals;
use crate::wire::{ForgeRelease, Released, event};
use crate::{Forge, Repository};

/// Why a delivery of another event announces nothing.
const OTHER_EVENT: &str = "the delivery is not of a release, a tag or a package";
/// Why an owner's delivery of another event announces nothing.
const OWNED_OTHER_EVENT: &str =
    "the delivery is not of a release, a tag, a package or the owner's repositories";
/// Why a release event of an unpublished release announces nothing.
const UNPUBLISHED: &str = "the release is not published, or is a draft";
/// Why a release of a repository whose releases the source does not
/// announce announces nothing.
const UNSIGNALLED: &str = "the source announces no releases of the repository";
/// Why a tag of a repository whose tags the source does not announce
/// announces nothing.
const UNTAGGED: &str = "the source announces no tags of the repository";
/// Why a package of a repository whose packages the source does not
/// announce announces nothing.
const UNPACKAGED: &str = "the source announces no packages of the repository";
/// Why a package linked to no repository announces nothing.
const UNLINKED: &str = "the package is linked to no repository";

/// What a delivery saying an owner's repositories changed is read as.
const MOVED: &str = "a repository event";
/// GitLab's hook of a tag pushed, whose hook of a branch pushed is another.
const TAG_PUSH: &str = "Tag Push Hook";
/// The actions of GitHub's package events of a version published.
const PACKAGE_ACTIONS: [&str; 2] = ["published", "updated"];
/// The action of Forgejo's package event of a version published.
const PACKAGE_CREATED: &str = "created";

/// A delivery's headers and its payload.
type Received<'a> = (&'a [(&'a str, &'a str)], &'a [u8]);

/// What herald reads of a delivery.
enum Read {
    /// What was done to a release.
    Release(ReleaseEvent),
    /// A tag made in this repository.
    Tag(RepositoryInfo),
    /// A package version published, linked to this repository or to none.
    Package(Option<RepositoryInfo>),
    /// The repositories of the owner at this path joined, left or changed
    /// (ADR-0041).
    Moved(String),
    /// Anything else.
    Other,
}

impl Read {
    /// What was done to a release, where that is what the delivery is of.
    fn released(self) -> Option<ReleaseEvent> {
        match self {
            Self::Release(released) => Some(released),
            _ => None,
        }
    }
}

/// What an owner source reads a delivery by: whether the owner holds the
/// repositories of a path, which it takes, and the signals of one by its
/// name.
type Choice<'a> = (&'a Selection, &'a dyn Fn(&str) -> Signals);

impl Forge {
    /// What a webhook delivery with `headers` and `payload` asks herald to
    /// announce for the source of `repository`, which announces `signals`:
    /// the release it publishes, a poll where it made a tag or published a
    /// package version the source announces, or nothing where it is of
    /// another event, of an unpublished release or a draft, of a package
    /// linked to no repository, or of a signal the source does not
    /// announce.
    ///
    /// # Errors
    ///
    /// When the payload is too large, is not the event its headers name,
    /// makes no event, or is of another repository than `repository`.
    pub fn hooked(
        self,
        received: Received<'_>,
        (repository, host): (&str, &str),
        signals: &Signals,
    ) -> Result<Hooked, SourceError> {
        let of = |what, source: &RepositoryInfo| {
            if source.path().eq_ignore_ascii_case(repository) {
                return Ok(());
            }
            Err(SourceError::Unreadable {
                what,
                reason: format!("it is not of {repository}, the repository its source names"),
            })
        };
        let api = self.api();
        match self.delivered(received)? {
            Read::Package(None) => Ok(Hooked::Nothing(UNLINKED)),
            Read::Package(Some(source)) => of(api.packages, &source).map(|()| packaged(signals)),
            Read::Tag(source) => of(api.tag, &source).map(|()| tagged(signals)),
            Read::Release(released) => {
                let source = released.source();
                of(api.event, source)?;
                if !signals.takes(Signal::Release) {
                    return Ok(Hooked::Nothing(UNSIGNALLED));
                }
                let event = self.announces(&released, signals.prerelease)?;
                let id = identified(api.event, source)?;
                let origin = crate::delivered::origin(self, host, (id.to_string(), named(source)));
                Ok(event.map_or(Hooked::Nothing(UNPUBLISHED), |event| {
                    Hooked::Event(event.from_origin(origin))
                }))
            }
            Read::Moved(_) | Read::Other => Ok(Hooked::Nothing(OTHER_EVENT)),
        }
    }

    /// What a webhook delivery of `owner`'s, `payload` with `headers`, asks
    /// herald to announce: the event of a release published in a
    /// repository `selection` admits by what the payload names, to announce
    /// once the owner's last membership record holds it, where the signals
    /// `signals` gives for the repository's name take its releases, told a
    /// pre-release as they say; or a poll where it made a tag or published
    /// a package version such a repository's signals take. A GitLab
    /// group's repositories include its subgroups' where `subgroups` says
    /// so.
    ///
    /// # Errors
    ///
    /// When the payload is not the event its headers name, or is of a
    /// repository `owner` does not hold.
    pub fn hooked_owned(
        self,
        received: Received<'_>,
        (owner, subgroups): (&str, bool),
        (selection, signals): Choice<'_>,
    ) -> Result<Hooked, SourceError> {
        let held = |what, holder: &str| {
            if self.holds((owner, subgroups), holder) {
                return Ok(());
            }
            Err(SourceError::Unreadable {
                what,
                reason: format!(
                    "it is not of a repository {owner}, the owner its source names, holds"
                ),
            })
        };
        let taken = |what, source: &RepositoryInfo| {
            held(what, holder(source.path()))?;
            let delivered = named(source);
            let admitted = selection.admits(&delivered);
            Ok(admitted.then(|| (signals(&delivered.name), delivered)))
        };
        let api = self.api();
        match self.delivered(received)? {
            Read::Moved(holder) => held(MOVED, &holder).map(|()| Hooked::Relist),
            Read::Package(None) => Ok(Hooked::Nothing(UNLINKED)),
            Read::Package(Some(source)) => Ok(taken(api.packages, &source)?
                .map_or(Hooked::Nothing(UNSELECTED), |(signals, _)| {
                    packaged(&signals)
                })),
            Read::Tag(source) => Ok(taken(api.tag, &source)?
                .map_or(Hooked::Nothing(UNSELECTED), |(signals, _)| tagged(&signals))),
            Read::Release(released) => {
                let source = released.source();
                let Some((signals, delivered)) = taken(api.event, source)? else {
                    return Ok(Hooked::Nothing(UNSELECTED));
                };
                if !signals.takes(Signal::Release) {
                    return Ok(Hooked::Nothing(UNSIGNALLED));
                }
                let event = self.announces(&released, signals.prerelease)?;
                let id = identified(api.event, source)?.to_string();
                Ok(
                    event.map_or(Hooked::Nothing(UNPUBLISHED), |event| Hooked::Member {
                        visibility: delivered.visibility,
                        event,
                        id,
                    }),
                )
            }
            Read::Other => Ok(Hooked::Nothing(OWNED_OTHER_EVENT)),
        }
    }

    /// The event a release event's payload announces, as the forge's CI
    /// hands it to a run, its pre-release told by `rule`: a published
    /// release that is not a draft, or nothing.
    ///
    /// # Errors
    ///
    /// When the payload is too large, is not the forge's release event, or
    /// makes no event.
    pub fn event(self, payload: &[u8], rule: PrereleaseRule) -> Result<Option<Event>, SourceError> {
        let headers = [(self.event_header(), self.release_event())];
        self.delivered((&headers, payload))?
            .released()
            .map_or(Ok(None), |released| self.announces(&released, rule))
    }

    /// The event `released` announces, its pre-release told by `rule`: a
    /// published release that is not a draft, one edited or one withdrawn,
    /// or nothing.
    fn announces(
        self,
        released: &ReleaseEvent,
        rule: PrereleaseRule,
    ) -> Result<Option<Event>, SourceError> {
        let did = match released.action() {
            ReleaseAction::Published => Released::Published,
            ReleaseAction::Edited => Released::Edited,
            ReleaseAction::Deleted => Released::Withdrawn,
            _ => return Ok(None),
        };
        let what = self.api().event;
        let source = released.source();
        let repository = Repository {
            id: identified(what, source)?,
            name: source.title().to_owned(),
            page: source.url().map(ToOwned::to_owned),
        };
        let found = ForgeRelease {
            released: did,
            ..ForgeRelease::listed(self, released.release())
        };
        event(what, &repository, found, rule)
    }

    /// What `payload`, delivered with `headers`, is of.
    fn delivered(self, (headers, payload): Received<'_>) -> Result<Read, SourceError> {
        let headers = Headers::received(headers.iter().copied());
        let Ok(delivery) = Delivery::from_forge(self.into(), &headers) else {
            return Ok(Read::Other);
        };
        let read = |what| {
            delivery
                .read_within(payload, &EventLimits::new().bytes(PARSE_LIMIT))
                .map_err(|error| SourceError::of_forge(what, &error))
        };
        self.read_as(&delivery, read)
    }

    /// `delivery`, read by `read` where herald reads its event.
    fn read_as(
        self,
        delivery: &Delivery,
        read: impl Fn(&'static str) -> Result<lunarlight_forge::Event, SourceError>,
    ) -> Result<Read, SourceError> {
        use lunarlight_forge::{Event as Forged, EventKind};

        let api = self.api();
        let what = match delivery.kind() {
            EventKind::Release => api.event,
            EventKind::Create => api.tag,
            EventKind::Push if delivery.name() == TAG_PUSH => api.tag,
            EventKind::Package => api.packages,
            EventKind::Repository | EventKind::InstallationRepositories => MOVED,
            _ => return Ok(Read::Other),
        };
        Ok(match read(what)? {
            Forged::Release(released) => Read::Release(released),
            Forged::Create(created) if created.tag().is_some() => {
                Read::Tag(created.source().clone())
            }
            Forged::Push(pushed) if !pushed.deleted() => Read::Tag(pushed.source().clone()),
            Forged::Package(package) if self.publishes(package.said()) => {
                Read::Package(package.source().cloned())
            }
            Forged::Repository(changed) => Read::Moved(holder(changed.repository()).to_owned()),
            Forged::InstallationRepositories(installed) => {
                let account = installed.installation().account();
                Read::Moved(account.map_or_else(String::new, |on| on.login().to_owned()))
            }
            _ => Read::Other,
        })
    }

    /// Whether a package's event of the action `said` is of a version
    /// published.
    fn publishes(self, said: &str) -> bool {
        match self {
            Self::Forgejo => said == PACKAGE_CREATED,
            Self::GitHub | Self::GitLab => PACKAGE_ACTIONS.contains(&said),
        }
    }
}

/// What a delivery of a tag asks of a source announcing `signals`: a poll,
/// where they take tags.
fn tagged(signals: &Signals) -> Hooked {
    if signals.takes(Signal::Tag) {
        Hooked::Poll
    } else {
        Hooked::Nothing(UNTAGGED)
    }
}

/// What a delivery of a package asks of a source announcing `signals`: a
/// poll, where they take packages.
fn packaged(signals: &Signals) -> Hooked {
    if signals.takes(Signal::Package) {
        Hooked::Poll
    } else {
        Hooked::Nothing(UNPACKAGED)
    }
}

/// The path of who holds the repository at `path`: nobody's, where it names
/// a repository alone.
fn holder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(holder, _)| holder)
}

/// The forge's id of `source`, a repository `what` is of.
fn identified(what: &'static str, source: &RepositoryInfo) -> Result<u64, SourceError> {
    source.id().ok_or_else(|| SourceError::Unreadable {
        what,
        reason: "its repository has no id".to_owned(),
    })
}

/// `source` as its delivery describes it, each thing the forge says.
fn named(source: &RepositoryInfo) -> Delivered {
    Delivered {
        name: source.name().to_owned(),
        path: source.path().to_owned(),
        topics: source.topics().map(<[String]>::to_vec),
        properties: source
            .properties()
            .map(|properties| properties.iter().cloned().collect()),
        visibility: source.visibility().map(seen_by),
        archived: source.archived(),
        fork: source.fork(),
        template: source.template(),
        language: source.language().map(ToOwned::to_owned),
    }
}

#[cfg(test)]
mod tests;
