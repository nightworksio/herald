use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::fmt::strtime;
use minijinja::{Environment, UndefinedBehavior, context};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::bounds::Sandbox;
use crate::escaping::safe_url;
use crate::interact::{Command, Said, Unchosen};
use crate::kind::{CHANGELOG_LINK, ENTRY_LINK, RELEASE_LINK};
use crate::markup::escaped;

/// One thing herald says where it takes commands, as `wording` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Phrase {
    /// A member is now subscribed to `project`.
    Subscribed,
    /// A member was subscribed to `project` already.
    AlreadySubscribed,
    /// A member is no longer subscribed to `project`.
    Unsubscribed,
    /// A member was not subscribed to `project`.
    NotSubscribed,
    /// Subscribing to `project` is not offered where it was asked.
    Unoffered,
    /// Nothing has been announced where a command was given.
    Nothing,
    /// More than one of `projects` is announced there.
    Many,
    /// `named` is not announced there; `projects` are.
    Unknown,
    /// `command` is not answered there.
    Disabled,
    /// herald could not answer.
    Unavailable,
    /// `changelog` found no notes.
    NoNotes,
    /// The link to the release, after `changelog`'s notes.
    ReleaseLink,
    /// The link to the changelog, after `changelog`'s notes.
    ChangelogLink,
    /// The button to a feed's entry.
    EntryLink,
    /// How `latest` writes the day a release happened, as a strftime
    /// pattern.
    Date,
    /// What `subscribe` does, as a destination lists it.
    DescribeSubscribe,
    /// What `unsubscribe` does.
    DescribeUnsubscribe,
    /// What `latest` does.
    DescribeLatest,
    /// What `changelog` does.
    DescribeChangelog,
    /// What the group of commands does, where they are grouped.
    DescribeGroup,
    /// What a command's `project` option names.
    DescribeProject,
    /// What a command's `share` option does.
    DescribeShare,
    /// The label of a post's subscribe button.
    SubscribeButton,
    /// What a press of the subscribe button is answered with at once, where
    /// the destination shows it to the member and herald's answer follows.
    Pressed,
    /// The label each mention of a subscriber shows, where the destination
    /// writes one: Microsoft Teams.
    Mentioned,
    /// Why a member was given a project's role, as an audit log records it.
    AuditSubscribed,
    /// Why a member's role was taken away, as an audit log records it.
    AuditUnsubscribed,
    /// The title of the test message `herald doctor --post` sends.
    TestTitle,
    /// The text of the test message `herald doctor --post` sends to `route`.
    TestBody,
    /// The label of a post's button that opens its pull request's review
    /// page (ADR-0098).
    ReviewButton,
    /// What a press of the review button is answered with: the pull
    /// request `repository`#`number` and its review `page`.
    Review,
    /// Why a presser herald does not know on the forge `forge` is refused.
    Unpeopled,
    /// Why a press that does not reach its offer is refused, its `reason`
    /// said.
    Unpressed,
}

impl Phrase {
    /// The longest description a destination lists: Discord's.
    pub const DESCRIPTION: usize = 100;
    /// The longest label a button takes: Slack's.
    pub const LABEL: usize = 75;
    /// The longest label a mention shows.
    pub const MENTIONED: usize = 32;

    /// What herald says where the config words nothing.
    #[must_use]
    pub const fn default_text(self) -> &'static str {
        match self {
            Self::Subscribed => "You will be mentioned when {{ project }} announces a release.",
            Self::AlreadySubscribed => {
                "You are already mentioned when {{ project }} announces a release."
            }
            Self::Unsubscribed => {
                "You will no longer be mentioned when {{ project }} announces a release."
            }
            Self::NotSubscribed => "You are not mentioned when {{ project }} announces a release.",
            Self::Unoffered => "Subscribing to {{ project }} is not offered here.",
            Self::Nothing => "Nothing has been announced here yet.",
            Self::Many => "More than one project is announced here; name one of {{ projects }}.",
            Self::Unknown => "{{ named }} is not announced here; name one of {{ projects }}.",
            Self::Disabled => "The command {{ command }} is not answered here.",
            Self::Unavailable => "herald could not answer just now; try again later.",
            Self::NoNotes => "No notes were announced.",
            Self::ReleaseLink => "Release",
            Self::ChangelogLink => "Changelog",
            Self::EntryLink => "Read",
            Self::Date => "%Y-%m-%d",
            Self::DescribeSubscribe => "Be mentioned when a project announces a release",
            Self::DescribeUnsubscribe => "Stop being mentioned when a project announces a release",
            Self::DescribeLatest => "Show what a project announced last",
            Self::DescribeChangelog => "Show the notes of what a project announced last",
            Self::DescribeGroup => "Ask herald about the projects it announces",
            Self::DescribeProject => "The project, where more than one is announced here",
            Self::DescribeShare => "Show the answer to the channel",
            Self::SubscribeButton => "Subscribe",
            Self::Pressed => "herald is on it; its answer follows in this conversation.",
            Self::Mentioned => "subscriber",
            Self::AuditSubscribed => "Subscribed through herald",
            Self::AuditUnsubscribed => "Unsubscribed through herald",
            Self::TestTitle => "herald test message",
            Self::TestBody => {
                "herald doctor --post sent this to check that the route {{ route }} reaches here. It announces nothing."
            }
            Self::ReviewButton => "Review",
            Self::Review => "Review [{{ repository }}#{{ number }}]({{ page }}) on its forge.",
            Self::Unpeopled => {
                "herald does not know who you are on {{ forge }}; ask the operator to add you."
            }
            Self::Unpressed => "This button does nothing now: {{ reason }}.",
        }
    }

    /// Its name, as `wording` writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Subscribed => "subscribed",
            Self::AlreadySubscribed => "already_subscribed",
            Self::Unsubscribed => "unsubscribed",
            Self::NotSubscribed => "not_subscribed",
            Self::Unoffered => "unoffered",
            Self::Nothing => "nothing",
            Self::Many => "many",
            Self::Unknown => "unknown",
            Self::Disabled => "disabled",
            Self::Unavailable => "unavailable",
            Self::NoNotes => "no_notes",
            Self::ReleaseLink => "release_link",
            Self::ChangelogLink => "changelog_link",
            Self::EntryLink => "entry_link",
            Self::Date => "date",
            Self::DescribeSubscribe => "describe_subscribe",
            Self::DescribeUnsubscribe => "describe_unsubscribe",
            Self::DescribeLatest => "describe_latest",
            Self::DescribeChangelog => "describe_changelog",
            Self::DescribeGroup => "describe_group",
            Self::DescribeProject => "describe_project",
            Self::DescribeShare => "describe_share",
            Self::SubscribeButton => "subscribe_button",
            Self::Pressed => "pressed",
            Self::Mentioned => "mentioned",
            Self::AuditSubscribed => "audit_subscribed",
            Self::AuditUnsubscribed => "audit_unsubscribed",
            Self::TestTitle => "test_title",
            Self::TestBody => "test_body",
            Self::ReviewButton => "review_button",
            Self::Review => "review",
            Self::Unpeopled => "unpeopled",
            Self::Unpressed => "unpressed",
        }
    }

    /// Every phrase.
    pub const ALL: [Self; 33] = [
        Self::Subscribed,
        Self::AlreadySubscribed,
        Self::Unsubscribed,
        Self::NotSubscribed,
        Self::Unoffered,
        Self::Nothing,
        Self::Many,
        Self::Unknown,
        Self::Disabled,
        Self::Unavailable,
        Self::NoNotes,
        Self::ReleaseLink,
        Self::ChangelogLink,
        Self::EntryLink,
        Self::Date,
        Self::DescribeSubscribe,
        Self::DescribeUnsubscribe,
        Self::DescribeLatest,
        Self::DescribeChangelog,
        Self::DescribeGroup,
        Self::DescribeProject,
        Self::DescribeShare,
        Self::SubscribeButton,
        Self::Pressed,
        Self::Mentioned,
        Self::AuditSubscribed,
        Self::AuditUnsubscribed,
        Self::TestTitle,
        Self::TestBody,
        Self::ReviewButton,
        Self::Review,
        Self::Unpeopled,
        Self::Unpressed,
    ];

    /// The phrase that labels the button of a link named `name`, where
    /// herald words one.
    #[must_use]
    pub fn link(name: &str) -> Option<Self> {
        match name {
            RELEASE_LINK => Some(Self::ReleaseLink),
            CHANGELOG_LINK => Some(Self::ChangelogLink),
            ENTRY_LINK => Some(Self::EntryLink),
            _ => None,
        }
    }

    /// The most characters a destination takes of it, where it is a
    /// description or a label.
    const fn longest(self) -> Option<usize> {
        match self {
            Self::DescribeSubscribe
            | Self::DescribeUnsubscribe
            | Self::DescribeLatest
            | Self::DescribeChangelog
            | Self::DescribeGroup
            | Self::DescribeProject
            | Self::DescribeShare => Some(Self::DESCRIPTION),
            Self::ReleaseLink
            | Self::ChangelogLink
            | Self::EntryLink
            | Self::SubscribeButton
            | Self::ReviewButton => Some(Self::LABEL),
            Self::Mentioned => Some(Self::MENTIONED),
            _ => None,
        }
    }
}

/// Whether `label` may be written inside a mention as it is: letters,
/// digits, spaces, `.` and `-`, starting with a letter or a digit.
fn mention_label(label: &str) -> bool {
    label.chars().next().is_some_and(char::is_alphanumeric)
        && label
            .chars()
            .all(|character| character.is_alphanumeric() || matches!(character, ' ' | '.' | '-'))
}

/// What herald says where it takes commands: each phrase as the config
/// words it, a template over `project`, `projects`, `named` and `command`,
/// or as herald words it by default.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Wording {
    worded: BTreeMap<Phrase, String>,
}

impl Wording {
    /// The wording `worded` gives, herald's own for every phrase it leaves
    /// out.
    #[must_use]
    pub fn of(worded: Option<&BTreeMap<Phrase, String>>) -> Self {
        Self {
            worded: worded.cloned().unwrap_or_default(),
        }
    }

    /// Whether every phrase `worded` gives can be said.
    ///
    /// # Errors
    ///
    /// The first that cannot, naming it and why.
    pub fn check(worded: &BTreeMap<Phrase, String>) -> Result<(), String> {
        let environment = environment();
        for (phrase, text) in worded {
            let name = phrase.name();
            if *phrase == Phrase::Date {
                strtime::format(text, Timestamp::UNIX_EPOCH).map_err(|error| {
                    format!("wording.{name} is not a strftime pattern: {error}")
                })?;
                continue;
            }
            if let Some(most) = phrase.longest()
                && !(1..=most).contains(&text.chars().count())
            {
                return Err(format!("wording.{name} takes 1 to {most} characters"));
            }
            if *phrase == Phrase::Mentioned && !mention_label(text) {
                return Err(format!(
                    "wording.{name} is shown as it is written, so it takes letters, digits, spaces, . and - alone"
                ));
            }
            environment
                .template_from_str(text)
                .map_err(|error| format!("wording.{name} is not a template: {error}"))?;
        }
        Ok(())
    }

    /// The text of `phrase`, as the config words it or herald does.
    #[must_use]
    pub fn text(&self, phrase: Phrase) -> &str {
        self.worded
            .get(&phrase)
            .map_or(phrase.default_text(), String::as_str)
    }

    /// What herald says back, `said` as this wording words it.
    #[must_use]
    pub fn say(&self, said: &Said) -> String {
        let one =
            |phrase, project: &str| self.render(phrase, &context! { project => escaped(project) });
        match said {
            Said::Subscribed(project) => one(Phrase::Subscribed, project),
            Said::AlreadySubscribed(project) => one(Phrase::AlreadySubscribed, project),
            Said::Unsubscribed(project) => one(Phrase::Unsubscribed, project),
            Said::NotSubscribed(project) => one(Phrase::NotSubscribed, project),
            Said::Unoffered(project) => one(Phrase::Unoffered, project),
            Said::Unchosen(unchosen) => self.unchosen(unchosen),
            Said::Disabled(command) => {
                self.render(Phrase::Disabled, &context! { command => command.name() })
            }
            Said::Unavailable => self.render(Phrase::Unavailable, &context! {}),
            Said::Review {
                repository,
                number,
                page,
            } => self.render(
                Phrase::Review,
                &context! { repository => escaped(repository), number, page => safe_url(page) },
            ),
            Said::Unpeopled(forge) => {
                self.render(Phrase::Unpeopled, &context! { forge => escaped(forge) })
            }
            Said::Unpressed(unbound) => self.render(
                Phrase::Unpressed,
                &context! { reason => escaped(&unbound.to_string()) },
            ),
        }
    }

    /// What `command` does, as a destination lists it.
    #[must_use]
    pub fn describe(&self, command: Command) -> &str {
        self.text(match command {
            Command::Subscribe => Phrase::DescribeSubscribe,
            Command::Unsubscribe => Phrase::DescribeUnsubscribe,
            Command::Latest => Phrase::DescribeLatest,
            Command::Changelog => Phrase::DescribeChangelog,
        })
    }

    /// The title and the text of the test message sent to `route`.
    #[must_use]
    pub fn test(&self, route: &str) -> (String, String) {
        let values = context! { route => escaped(route) };
        (
            self.render(Phrase::TestTitle, &values),
            self.render(Phrase::TestBody, &values),
        )
    }

    /// What a press of the subscribe button is answered with at once.
    #[must_use]
    pub fn pressed(&self) -> String {
        self.render(Phrase::Pressed, &context! {})
    }

    /// The label each mention of a subscriber shows.
    #[must_use]
    pub fn mentioned(&self) -> &str {
        self.text(Phrase::Mentioned)
    }

    /// The day `at`, as `latest` writes it.
    #[must_use]
    pub fn date(&self, at: Timestamp) -> String {
        strtime::format(self.text(Phrase::Date), at).unwrap_or_default()
    }

    fn unchosen(&self, unchosen: &Unchosen) -> String {
        let listed = |known: &[String]| {
            known
                .iter()
                .map(|project| escaped(project))
                .collect::<Vec<_>>()
                .join(", ")
        };
        match unchosen {
            Unchosen::Nothing => self.render(Phrase::Nothing, &context! {}),
            Unchosen::Many(known) => {
                self.render(Phrase::Many, &context! { projects => listed(known) })
            }
            Unchosen::Unknown { named, known } => self.render(
                Phrase::Unknown,
                &context! { named => escaped(named), projects => listed(known) },
            ),
        }
    }

    /// `phrase` rendered with `values`, or herald's own text where the
    /// config's cannot be.
    fn render(&self, phrase: Phrase, values: &minijinja::Value) -> String {
        let environment = environment();
        environment
            .render_str(self.text(phrase), values)
            .or_else(|_| environment.render_str(phrase.default_text(), values))
            .unwrap_or_default()
    }
}

/// The environment wording renders in: herald's template sandbox, with an
/// undefined value written as nothing.
fn environment() -> Environment<'static> {
    let mut environment = Environment::new();
    environment.set_fuel(Some(Sandbox::DEFAULT.fuel));
    environment.set_recursion_limit(Sandbox::DEFAULT.recursion);
    environment.set_undefined_behavior(UndefinedBehavior::Lenient);
    environment
}

#[cfg(test)]
mod tests;
