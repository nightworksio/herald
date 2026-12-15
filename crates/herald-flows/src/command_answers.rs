//! A command a member gave, answered: subscribing by role or by the store,
//! and what a project last announced, shown with a route's template
//! (ADR-0016).

use herald_config::{Config, RouteConfig};
use herald_core::{
    Answering, Asked, CHANGELOG_LINK, Command, Context, DestinationName, Draft, Event, Latest,
    Phrase, Place, Pressed, RELEASE_LINK, RouteId, Said, Subscription, Wording, announced,
    body_template, chosen, chunk, completions, escaped, safe_url, title_template,
};
use herald_kinds::{Interacted, Replying};
use herald_ports::{Announcements, Store, StoreError, Subscriptions};
use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_http::Http;

use crate::announce::Ports;
use crate::command_requests::{answered, sent};
use crate::prepare::Connected;

/// What herald answers a command: Markdown, who sees it, and what kept herald
/// from answering, for its log, where something did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// The answer, in Markdown.
    pub said: String,
    /// Whether the channel sees it, or the asker alone.
    pub public: bool,
    /// What kept herald from answering, where something did.
    pub trouble: Option<String>,
    /// The button it carries, to the asker alone, where it carries one.
    pub button: Option<herald_core::AnswerButton>,
}

/// What herald replies before it is worded.
enum Reply {
    /// Something herald says, to the asker alone.
    Told(Said),
    /// What herald could not answer, for its log.
    Unavailable(String),
    /// What a project announced, shown as `public` says.
    Shown { said: String, public: bool },
}

impl Reply {
    fn unavailable(trouble: impl Into<String>) -> Self {
        Self::Unavailable(trouble.into())
    }

    /// The reply as `wording` words it.
    fn worded(self, wording: &Wording) -> Answer {
        match self {
            Self::Told(said) => Answer {
                said: wording.say(&said),
                public: false,
                trouble: None,
                button: None,
            },
            Self::Unavailable(trouble) => Answer {
                said: wording.say(&Said::Unavailable),
                public: false,
                trouble: Some(trouble),
                button: None,
            },
            Self::Shown { said, public } => Answer {
                said,
                public,
                trouble: None,
                button: None,
            },
        }
    }
}

/// The routes of `config` that announce on `destination` in `place`.
fn placed<'a>(
    config: &'a Config,
    destination: &DestinationName,
    place: &Place,
) -> Vec<&'a RouteConfig> {
    config
        .routes
        .iter()
        .filter(|route| {
            &route.route.destination == destination
                && route
                    .options
                    .place()
                    .is_some_and(|channel| place.is(channel))
        })
        .collect()
}

fn id<'r>(route: &'r &RouteConfig) -> &'r RouteId {
    &route.route.id
}

/// What herald answers `asked`, given on a destination of `connected`, with
/// what the store of `ports` keeps.
pub async fn interact<S: Store, C: Clock, G, H: Http>(
    config: &Config,
    connected: &Connected<H>,
    ports: &Ports<'_, S, C, G>,
    asked: &Asked,
) -> Answer {
    reply(config, connected, ports, asked)
        .await
        .worded(&wording(connected, &asked.destination))
}

/// What herald answers a command given on `destination` of `connected`
/// that it could not take up, for `trouble`.
pub(crate) fn unanswerable<H>(
    connected: &Connected<H>,
    destination: &DestinationName,
    trouble: String,
) -> Answer {
    Reply::unavailable(trouble).worded(&wording(connected, destination))
}

/// What a press on `destination` of `connected` that names no button is
/// answered, to the presser alone, `reason` said, and `trouble` kept for
/// the log where something kept herald from reading what it names.
fn unnamed<H>(
    connected: &Connected<H>,
    destination: &DestinationName,
    reason: String,
    trouble: Option<String>,
) -> Answer {
    Answer {
        said: wording(connected, destination).say(&Said::Refused(reason)),
        public: false,
        trouble,
        button: None,
    }
}

/// How `destination` of `connected` words what herald says.
pub(crate) fn wording<H>(connected: &Connected<H>, destination: &DestinationName) -> Wording {
    connected
        .interacting(destination)
        .map_or_else(Wording::default, |(interacting, _)| {
            interacting.answering().wording
        })
}

async fn reply<S: Store, C: Clock, G, H: Http>(
    config: &Config,
    connected: &Connected<H>,
    ports: &Ports<'_, S, C, G>,
    asked: &Asked,
) -> Reply {
    let disabled = || Reply::Told(Said::Disabled(asked.command));
    let Some((interacting, http)) = connected.interacting(&asked.destination) else {
        return disabled();
    };
    let answering = interacting.answering();
    if !answering.takes(asked.command) {
        return disabled();
    }
    let placed = placed(config, &asked.destination, &asked.place);
    let every_latest = match ports.store.announcements().every_latest().await {
        Ok(every_latest) => every_latest,
        Err(error) => return Reply::unavailable(error.to_string()),
    };
    let here = match chosen(
        asked.project.as_deref(),
        &announced(&every_latest, &placed, id),
    ) {
        Ok(here) => here,
        Err(unchosen) => return Reply::Told(Said::Unchosen(unchosen)),
    };
    match asked.command {
        Command::Subscribe | Command::Unsubscribe => {
            let routes: Vec<&RouteConfig> = placed
                .iter()
                .copied()
                .filter(|route| here.latest.routes.contains(&route.route.id))
                .collect();
            let now = ports.clock.now();
            subscribing(
                (interacting, http, now),
                ports.store,
                asked,
                here.latest,
                &routes,
            )
            .await
        }
        Command::Latest | Command::Changelog => {
            latest_reply(config, &answering, asked, here.latest, here.route)
        }
    }
}

/// The projects announced on `destination` in `place` whose names hold
/// `typed`, as completions of it.
///
/// # Errors
///
/// When the store cannot list what its projects last announced.
pub async fn completed<S: Store>(
    config: &Config,
    store: &S,
    destination: &DestinationName,
    place: &Place,
    typed: &str,
) -> Result<Vec<String>, StoreError> {
    let every_latest = store.announcements().every_latest().await?;
    let placed = placed(config, destination, place);
    Ok(completions(typed, &announced(&every_latest, &placed, id)))
}

/// What completions that could not be offered, as the store could not list
/// the projects for `error`, are logged as.
pub(crate) fn unlisted(error: &StoreError) -> String {
    format!("completions could not be offered: the projects could not be listed: {error}")
}

/// Sends `answer` where `replying` names, on `destination` of `connected`, in
/// as many parts as its destination needs, at `now`.
///
/// # Errors
///
/// When the destination takes no commands, or refuses a part.
pub async fn replied<H: Http>(
    connected: &Connected<H>,
    destination: &DestinationName,
    replying: &Replying,
    answer: &Answer,
    now: Timestamp,
) -> Result<(), String> {
    let (interacting, http) = connected
        .interacting(destination)
        .ok_or_else(|| format!("{} takes no commands", destination.as_str()))?;
    let (dialect, room) = interacting.room();
    let parts = chunk(&answer.said, dialect, room);
    let requests = match &answer.button {
        Some(button) => interacting.answered_with(replying, &parts, button),
        None => interacting.answered(replying, &parts, answer.public),
    };
    for request in requests {
        sent(interacting, http, request, now).await?;
    }
    Ok(())
}

/// `pressed`, and where its answer goes, with the button its destination
/// reads it names, where it names its button by something read first, sent
/// at `now`: a Matrix `done` names herald's answer it replies to
/// (ADR-0106).
///
/// # Errors
///
/// The answer refusing a press that names no button.
pub(crate) async fn named<H: Http>(
    connected: &Connected<H>,
    pressed: Pressed,
    replying: Replying,
    now: Timestamp,
) -> Result<(Pressed, Replying), Answer> {
    let Some((interacting, http)) = connected.interacting(&pressed.destination) else {
        return Ok((pressed, replying));
    };
    let mut answers = Vec::new();
    for request in interacting.press_reads(&replying) {
        match answered(interacting, http, request, now).await {
            Ok(answer) => answers.push(answer),
            Err(error) => {
                let trouble = format!("what a press names could not be read: {error}");
                return Err(unnamed(
                    connected,
                    &pressed.destination,
                    UNREAD.to_owned(),
                    Some(trouble),
                ));
            }
        }
    }
    let destination = pressed.destination.clone();
    interacting
        .press_read(pressed, replying, &answers)
        .map_err(|reason| unnamed(connected, &destination, reason, None))
}

/// Says that the command `asked`, carried where no endpoint answered it,
/// is being worked, where its destination waits for that: a Discord
/// interaction the gateway carried, sent at `now`.
///
/// # Errors
///
/// When the destination takes no commands, or refuses it.
pub async fn deferral<H: Http>(
    connected: &Connected<H>,
    destination: &DestinationName,
    replying: &Replying,
    asked: &Asked,
    now: Timestamp,
) -> Result<(), String> {
    let (interacting, http) = connected
        .interacting(destination)
        .ok_or_else(|| format!("{} takes no commands", destination.as_str()))?;
    match interacting.deferred(replying, asked) {
        Some(request) => sent(interacting, http, request, now).await,
        None => Ok(()),
    }
}

/// Says a press `replying` names on `destination` of `connected` is being
/// worked, where the destination waits for that.
///
/// # Errors
///
/// Why it could not be said.
pub async fn press_deferral<H: Http>(
    connected: &Connected<H>,
    destination: &DestinationName,
    replying: &Replying,
    now: Timestamp,
) -> Result<(), String> {
    let (interacting, http) = connected
        .interacting(destination)
        .ok_or_else(|| format!("{} takes no presses", destination.as_str()))?;
    match interacting.press_deferred(replying) {
        Some(request) => sent(interacting, http, request, now).await,
        None => Ok(()),
    }
}

/// Whether `asked` subscribes, or unsubscribes, a member who `holds` the
/// subscription already, or else what herald says instead.
fn decided(asked: &Asked, holds: bool) -> Result<bool, fn(String) -> Said> {
    match (asked.command, asked.toggles, holds) {
        (Command::Subscribe, _, false) => Ok(true),
        (Command::Subscribe, false, true) => Err(Said::AlreadySubscribed),
        (_, _, true) => Ok(false),
        (_, _, false) => Err(Said::NotSubscribed),
    }
}

/// `asked` worked at `now` for the member who gave it on `routes`, the
/// routes announcing `latest` where it was given: by the opt-in roles the
/// destination gives, or else by the subscriptions the store keeps.
async fn subscribing<S: Store, H: Http>(
    (interacting, http, now): (&Interacted, &H, Timestamp),
    store: &S,
    asked: &Asked,
    latest: &Latest,
    routes: &[&RouteConfig],
) -> Reply {
    if interacting.gives_roles() {
        return by_role((interacting, http, now), asked, &latest.project, routes).await;
    }
    by_store(store, asked, &latest.project, routes).await
}

/// What herald says once `asked` subscribed the member to `project`, where
/// `give`, or else unsubscribed them.
fn toggled(project: &str, give: bool) -> Reply {
    let project = project.to_owned();
    Reply::Told(if give {
        Said::Subscribed(project)
    } else {
        Said::Unsubscribed(project)
    })
}

/// `asked` worked at `now` by giving or taking each opt-in role of
/// `routes`, so the member is mentioned when `project` announces.
async fn by_role<H: Http>(
    (interacting, http, now): (&Interacted, &H, Timestamp),
    asked: &Asked,
    project: &str,
    routes: &[&RouteConfig],
) -> Reply {
    let mut roles: Vec<String> = Vec::new();
    for role in routes
        .iter()
        .filter_map(|route| route.options.opt_in_role())
    {
        if !roles.contains(&role) {
            roles.push(role);
        }
    }
    let (Some(member), false) = (&asked.member, roles.is_empty()) else {
        return Reply::Told(Said::Unoffered(project.to_owned()));
    };
    let holds = roles.iter().any(|role| member.roles.contains(role));
    let give = match decided(asked, holds) {
        Ok(give) => give,
        Err(said) => return Reply::Told(said(project.to_owned())),
    };
    for role in &roles {
        let Some(request) = interacting.role(&member.guild, &asked.user, role, give) else {
            return Reply::unavailable(
                "a role could not be asked of Discord: an id is not written as Discord writes one",
            );
        };
        if let Err(trouble) = sent(interacting, http, request, now).await {
            return Reply::unavailable(trouble);
        }
    }
    toggled(project, give)
}

/// `asked` worked by keeping or forgetting the member's subscription to
/// `project` in `store`, where `routes` mention subscribers.
async fn by_store<S: Store>(
    store: &S,
    asked: &Asked,
    project: &str,
    routes: &[&RouteConfig],
) -> Reply {
    if !routes
        .iter()
        .any(|route| route.route.delivery.mentions.subscribers)
    {
        return Reply::Told(Said::Unoffered(project.to_owned()));
    }
    let subscribers = match store
        .subscriptions()
        .subscribers(&asked.destination, project)
        .await
    {
        Ok(subscribers) => subscribers,
        Err(error) => return Reply::unavailable(error.to_string()),
    };
    let holds = subscribers
        .iter()
        .any(|subscription| subscription.subscriber == asked.user);
    let give = match decided(asked, holds) {
        Ok(give) => give,
        Err(said) => return Reply::Told(said(project.to_owned())),
    };
    let subscription = Subscription {
        destination: asked.destination.clone(),
        project: project.to_owned(),
        subscriber: asked.user.clone(),
        inbox: None,
        pending: None,
    };
    let written = if give {
        store.subscriptions().subscribe(&subscription).await
    } else {
        store.subscriptions().unsubscribe(&subscription).await
    };
    match written {
        Ok(()) => toggled(project, give),
        Err(error) => Reply::unavailable(error.to_string()),
    }
}

/// Why a route that names no template answers no command.
const UNTEMPLATED: &str = "the route names no template to answer with";

/// Why a press is refused where what names its button could not be read.
const UNREAD: &str = "herald could not read what your press names; try again later";

/// What `latest` or `changelog` shows of `latest`, rendered with the
/// template `answering` names, or else the one `route` renders its kind
/// with.
fn latest_reply(
    config: &Config,
    answering: &Answering,
    asked: &Asked,
    latest: &Latest,
    route: &RouteConfig,
) -> Reply {
    let shown = latest.shown(answering.prereleases);
    let event = match Event::normalise(Draft {
        identity: format!("latest/{}", latest.project),
        kind: shown.kind.clone(),
        project: latest.project.clone(),
        title: shown.title.clone(),
        body: shown.body.clone(),
        links: shown.links.clone(),
        attributes: shown.attributes.clone(),
        occurred: shown.occurred,
    }) {
        Ok(event) => event,
        Err(problem) => return Reply::unavailable(problem.to_string()),
    };
    let Some(template) = answering.template.clone().or_else(|| {
        route
            .route
            .rendering
            .as_ref()
            .and_then(|rendering| rendering.of(event.kind()))
            .cloned()
    }) else {
        return Reply::unavailable(UNTEMPLATED);
    };
    let context = Context {
        event: &event,
        route: &route.route.id,
        herald: herald_core::itself::VERSION,
        group: None,
        view: None,
    };
    let said = if asked.command == Command::Latest {
        config
            .templates
            .render_line(&title_template(&template), &context)
            .map(|title| latest_text(&title, &event, &answering.wording))
    } else {
        config
            .templates
            .render(&body_template(&template), &context)
            .map(|body| changelog_text(&body, &event, &answering.wording))
    };
    match said {
        Ok(said) => Reply::Shown {
            said,
            public: answering.replies.public(asked.command, asked.share),
        },
        Err(error) => Reply::unavailable(error.to_string()),
    }
}

/// What `latest` answers: the title, linked to the release, and the day it
/// happened.
fn latest_text(title: &str, event: &Event, wording: &Wording) -> String {
    let title = escaped(title);
    let headline = match event.link(RELEASE_LINK).or_else(|| event.first_link()) {
        Some(link) => format!("**[{title}]({})**", safe_url(link)),
        None => format!("**{title}**"),
    };
    format!("{headline}\n{}", wording.date(event.occurred()))
}

/// What `changelog` answers: the notes, and a link to the changelog or the
/// release.
fn changelog_text(body: &str, event: &Event, wording: &Wording) -> String {
    let notes = body.trim();
    let notes = if notes.is_empty() {
        wording.text(Phrase::NoNotes)
    } else {
        notes
    };
    let link = event
        .link(CHANGELOG_LINK)
        .map(|link| (wording.text(Phrase::ChangelogLink), link))
        .or_else(|| {
            event
                .link(RELEASE_LINK)
                .map(|link| (wording.text(Phrase::ReleaseLink), link))
        });
    match link {
        Some((name, link)) => format!("{notes}\n\n[{name}]({})", safe_url(link)),
        None => notes.to_owned(),
    }
}
