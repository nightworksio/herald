use std::collections::BTreeMap;

use jiff::fmt::strtime;
use jiff::{SignedDuration, Timestamp};
use lunarlight_said::{Message, Name};
use minijinja::{Environment, UndefinedBehavior, context};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::bounds::Sandbox;
use crate::escaping::safe_url;
use crate::interact::{Command, Doing, Said, Unchosen};
use crate::kind::{CHANGELOG_LINK, ENTRY_LINK, RELEASE_LINK};
use crate::markup::escaped;
use crate::messages;
use crate::offer::{Offered, Verb, lasting, short_head};

/// How `latest` writes the day a release happened, unless the config says.
const DATE: &str = "%Y-%m-%d";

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
    /// The label of a post's button that re-runs a re-run plan's job.
    RerunButton,
    /// The label of a post's button that snoozes its pull request's nudges
    /// for `lasts`, in words.
    SnoozeButton,
    /// The label of a post's button that adds its pull request to a merge
    /// queue.
    QueueButton,
    /// The label of a post's button that takes its pull request out of a
    /// merge queue.
    DequeueButton,
    /// The label of the button that confirms a press.
    ConfirmButton,
    /// The label of the button of a confirm dialog that does nothing.
    CancelButton,
    /// The label of the button a presser presses once signed in.
    DoneButton,
    /// The title of a platform's confirm dialog.
    ConfirmTitle,
    /// What a press of Re-run will do: re-run the job `job`.
    RerunWill,
    /// What a press of Snooze will do: snooze its nudges for `lasts`.
    SnoozeWill,
    /// What a press of Queue will do.
    QueueWill,
    /// What a press of Dequeue will do.
    DequeueWill,
    /// What a press of Review will do where its source approves as the
    /// person.
    ApproveWill,
    /// What a press will do to the pull request `repository`#`number` at the
    /// head `head`: `will`.
    Acting,
    /// How a presser signs in: at `page` with `code`, within `lasts`.
    SignIn,
    /// Why a Done press is refused where the presser has not finished
    /// signing in.
    Unfinished,
    /// Why a Done press is refused where no sign-in of the presser is kept.
    Unsigned,
    /// Why a press is refused where the presser signed in as `login`, not as
    /// the person the operator names.
    Differs,
    /// Why a press is refused where its offer was taken in hand already.
    InHand,
    /// Why a press did nothing: `reason`.
    Refused,
    /// How a presser with no stored Approve token for the source `source`
    /// hands one over at `page` until `until`, the token also reading its
    /// user where `whose` and its end where `expiry` (ADR-0110).
    HandOverPage,
    /// How a presser with no stored Approve token for the source `source`
    /// has the operator store one for the person `person`, the token also
    /// reading its user where `whose` and its end where `expiry` (ADR-0110).
    HandOverOperator,
    /// Why a stored Approve token was deleted: GitLab named `approvers`,
    /// not the presser, as having approved with it (ADR-0110).
    Unowned,
    /// That the presser's stored Approve token ends at `ends` (ADR-0110).
    TokenEnds,
    /// What a press of Re-run did to `repository`#`number`.
    Reran,
    /// What a press of Snooze did to `repository`#`number`: snoozed until
    /// `until`.
    Snoozed,
    /// What a press of Queue did to `repository`#`number`.
    Queued,
    /// What a press of Dequeue did to `repository`#`number`.
    Dequeued,
    /// What a press of Review did to `repository`#`number` where its source
    /// approves as the person.
    Approved,
    /// How a post's buttons are pressed where its platform carries none:
    /// by a reply to the post giving one of `commands`.
    ActCommands,
    /// How an answer's button `label` is pressed where its platform
    /// carries none: by a reply to the answer giving `command`.
    ReplyButton,
    /// The line a press's step is told in: what it `did`, pressed `by`
    /// (ADR-0108).
    Told,
    /// Who pressed, in that line, where it names no login.
    Someone,
}

impl Phrase {
    /// The longest description a destination lists: Discord's.
    pub const DESCRIPTION: usize = 100;
    /// The longest label a button takes: Slack's.
    pub const LABEL: usize = 75;
    /// The longest label a mention shows.
    pub const MENTIONED: usize = 32;

    /// What herald says where the config words nothing, of a phrase that
    /// takes no values: a message of herald's catalog, or for `date` a
    /// pattern.
    #[must_use]
    pub fn fixed(self) -> Option<&'static str> {
        let message = match self {
            Self::Date => return Some(DATE),
            Self::Nothing => messages::nothing(),
            Self::Unavailable => messages::unavailable(),
            Self::NoNotes => messages::no_notes(),
            Self::ReleaseLink => messages::release_link(),
            Self::ChangelogLink => messages::changelog_link(),
            Self::EntryLink => messages::entry_link(),
            Self::DescribeSubscribe => messages::describe_subscribe(),
            Self::DescribeUnsubscribe => messages::describe_unsubscribe(),
            Self::DescribeLatest => messages::describe_latest(),
            Self::DescribeChangelog => messages::describe_changelog(),
            Self::DescribeGroup => messages::describe_group(),
            Self::DescribeProject => messages::describe_project(),
            Self::DescribeShare => messages::describe_share(),
            Self::SubscribeButton => messages::subscribe_button(),
            Self::Pressed => messages::pressed(),
            Self::Mentioned => messages::mentioned(),
            Self::AuditSubscribed => messages::audit_subscribed(),
            Self::AuditUnsubscribed => messages::audit_unsubscribed(),
            Self::TestTitle => messages::test_title(),
            Self::ReviewButton => messages::review_button(),
            Self::RerunButton => messages::rerun_button(),
            Self::QueueButton => messages::queue_button(),
            Self::DequeueButton => messages::dequeue_button(),
            Self::ConfirmButton => messages::confirm_button(),
            Self::CancelButton => messages::cancel_button(),
            Self::DoneButton => messages::done_button(),
            Self::ConfirmTitle => messages::confirm_title(),
            Self::QueueWill => messages::queue_will(),
            Self::DequeueWill => messages::dequeue_will(),
            Self::ApproveWill => messages::approve_will(),
            Self::Unfinished => messages::unfinished(),
            Self::Unsigned => messages::unsigned(),
            Self::InHand => messages::in_hand(),
            Self::Someone => messages::someone(),
            Self::Subscribed
            | Self::AlreadySubscribed
            | Self::Unsubscribed
            | Self::NotSubscribed
            | Self::Unoffered
            | Self::Many
            | Self::Unknown
            | Self::Disabled
            | Self::TestBody
            | Self::Review
            | Self::Unpeopled
            | Self::Unpressed
            | Self::SnoozeButton
            | Self::RerunWill
            | Self::SnoozeWill
            | Self::Acting
            | Self::SignIn
            | Self::Differs
            | Self::Refused
            | Self::HandOverPage
            | Self::HandOverOperator
            | Self::Unowned
            | Self::TokenEnds
            | Self::Reran
            | Self::Snoozed
            | Self::Queued
            | Self::Dequeued
            | Self::Approved
            | Self::ActCommands
            | Self::ReplyButton
            | Self::Told => return None,
        };
        message.fixed()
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
            Self::RerunButton => "rerun_button",
            Self::SnoozeButton => "snooze_button",
            Self::QueueButton => "queue_button",
            Self::DequeueButton => "dequeue_button",
            Self::ConfirmButton => "confirm_button",
            Self::CancelButton => "cancel_button",
            Self::DoneButton => "done_button",
            Self::ConfirmTitle => "confirm_title",
            Self::RerunWill => "rerun_will",
            Self::SnoozeWill => "snooze_will",
            Self::QueueWill => "queue_will",
            Self::DequeueWill => "dequeue_will",
            Self::ApproveWill => "approve_will",
            Self::Acting => "acting",
            Self::SignIn => "sign_in",
            Self::Unfinished => "unfinished",
            Self::Unsigned => "unsigned",
            Self::Differs => "differs",
            Self::InHand => "in_hand",
            Self::Refused => "refused",
            Self::HandOverPage => "hand_over_page",
            Self::HandOverOperator => "hand_over_operator",
            Self::Unowned => "unowned",
            Self::TokenEnds => "token_ends",
            Self::Reran => "reran",
            Self::Snoozed => "snoozed",
            Self::Queued => "queued",
            Self::Dequeued => "dequeued",
            Self::Approved => "approved",
            Self::ActCommands => "act_commands",
            Self::ReplyButton => "reply_button",
            Self::Told => "told",
            Self::Someone => "someone",
        }
    }

    /// Every phrase.
    pub const ALL: [Self; 66] = [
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
        Self::RerunButton,
        Self::SnoozeButton,
        Self::QueueButton,
        Self::DequeueButton,
        Self::ConfirmButton,
        Self::CancelButton,
        Self::DoneButton,
        Self::ConfirmTitle,
        Self::RerunWill,
        Self::SnoozeWill,
        Self::QueueWill,
        Self::DequeueWill,
        Self::ApproveWill,
        Self::Acting,
        Self::SignIn,
        Self::Unfinished,
        Self::Unsigned,
        Self::Differs,
        Self::InHand,
        Self::Refused,
        Self::HandOverPage,
        Self::HandOverOperator,
        Self::Unowned,
        Self::TokenEnds,
        Self::Reran,
        Self::Snoozed,
        Self::Queued,
        Self::Dequeued,
        Self::Approved,
        Self::ActCommands,
        Self::ReplyButton,
        Self::Told,
        Self::Someone,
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
            | Self::ReviewButton
            | Self::RerunButton
            | Self::SnoozeButton
            | Self::QueueButton
            | Self::DequeueButton
            | Self::ConfirmButton
            | Self::CancelButton
            | Self::DoneButton
            | Self::ConfirmTitle => Some(Self::LABEL),
            Self::Mentioned => Some(Self::MENTIONED),
            _ => None,
        }
    }
}

/// Whether `label` may be written inside a mention as it is: letters,
/// digits, spaces, `.` and `-`, starting with a letter or a digit.
#[must_use]
pub fn mention_label(label: &str) -> bool {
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

    /// The text of `phrase`, one that takes no values, as the config words
    /// it or herald does; nothing of one that takes some.
    #[must_use]
    pub fn text(&self, phrase: Phrase) -> &str {
        self.worded
            .get(&phrase)
            .map(String::as_str)
            .or_else(|| phrase.fixed())
            .unwrap_or_default()
    }

    /// What herald says back, `said` as this wording words it.
    #[must_use]
    pub fn say(&self, said: &Said) -> String {
        let project = |phrase, project: &str, own| self.one(phrase, ("project", project), own);
        match said {
            Said::Subscribed(of) => project(Phrase::Subscribed, of, messages::subscribed),
            Said::AlreadySubscribed(of) => {
                project(Phrase::AlreadySubscribed, of, messages::already_subscribed)
            }
            Said::Unsubscribed(of) => project(Phrase::Unsubscribed, of, messages::unsubscribed),
            Said::NotSubscribed(of) => project(Phrase::NotSubscribed, of, messages::not_subscribed),
            Said::Unoffered(of) => project(Phrase::Unoffered, of, messages::unoffered),
            Said::Unchosen(unchosen) => self.unchosen(unchosen),
            Said::Disabled(command) => {
                let command = command.name();
                let own = messages::disabled(Name::of(command));
                self.render(Phrase::Disabled, &context! { command }, own)
            }
            Said::Unavailable => self.plain(Phrase::Unavailable),
            Said::Review {
                repository,
                number,
                page,
            } => {
                let (repository, page) = (escaped(repository), safe_url(page));
                let values = context! { repository => &repository, number, page => &page };
                let own = messages::review(&repository, *number, &page);
                self.render(Phrase::Review, &values, own)
            }
            Said::Unpeopled(forge) => {
                self.one(Phrase::Unpeopled, ("forge", forge), messages::unpeopled)
            }
            Said::Unpressed(unbound) => self.render(
                Phrase::Unpressed,
                &context! { reason => escaped(&unbound.to_string()) },
                messages::unpressed(unbound),
            ),
            Said::Confirming(doing) => self.acting(doing, escaped),
            Said::SigningIn {
                doing,
                page,
                code,
                lasts,
            } => {
                let sign_in = self.sign_in(page, code, *lasts);
                match doing {
                    Some(doing) => format!("{} {sign_in}", self.acting(doing, escaped)),
                    None => sign_in,
                }
            }
            Said::Unfinished => self.plain(Phrase::Unfinished),
            Said::Unsigned => self.plain(Phrase::Unsigned),
            Said::Differs(login) => self.one(Phrase::Differs, ("login", login), messages::differs),
            Said::InHand => self.plain(Phrase::InHand),
            Said::Refused(reason) => {
                self.one(Phrase::Refused, ("reason", reason), messages::refused)
            }
            Said::Done(doing, until) => self.done(doing, *until).to_string(),
            Said::HandOverPage {
                source,
                page,
                until,
                expiry,
                whose,
            } => {
                let (source, page) = (escaped(source), safe_url(page));
                let until = until.to_string();
                let values =
                    context! { source => &source, page => &page, until => &until, expiry, whose };
                let (whose, expiry) = (asked(*whose), asked(*expiry));
                let own = messages::hand_over_page(&source, whose, expiry, &page, &until);
                self.render(Phrase::HandOverPage, &values, own)
            }
            Said::HandOverOperator {
                source,
                person,
                expiry,
                whose,
            } => {
                let (source, person) = (escaped(source), escaped(person));
                let values = context! { source => &source, person => &person, expiry, whose };
                let (whose, expiry) = (asked(*whose), asked(*expiry));
                let own = messages::hand_over_operator(&source, whose, expiry, &person);
                self.render(Phrase::HandOverOperator, &values, own)
            }
            Said::Unowned(approvers) => {
                let approvers = approvers.join(", ");
                self.one(
                    Phrase::Unowned,
                    ("approvers", &approvers),
                    messages::unowned,
                )
            }
            Said::TokenEnds(ends) => {
                let ends = ends.to_string();
                let own = messages::token_ends(&ends);
                self.render(Phrase::TokenEnds, &context! { ends => &ends }, own)
            }
        }
    }

    /// How a presser signs in at `page` with `code`, within `lasts`.
    fn sign_in(&self, page: &str, code: &str, lasts: SignedDuration) -> String {
        let (page, code, lasts) = (safe_url(page), escaped(code), lasting(lasts));
        let values = context! { page => &page, code => &code, lasts => lasts.to_string() };
        let own = messages::sign_in(&page, &code, &lasts);
        self.render(Phrase::SignIn, &values, own)
    }

    /// `phrase` with its one value, `text` by its `name`, escaped for
    /// Markdown.
    fn one(
        &self,
        phrase: Phrase,
        (name, text): (&'static str, &str),
        own: fn(&str) -> Message<'_>,
    ) -> String {
        let text = escaped(text);
        let values = minijinja::Value::from(BTreeMap::from([(name, text.clone())]));
        self.render(phrase, &values, own(&text))
    }

    /// The label of `offered`'s button: its verb's, a snooze's naming its
    /// length in words.
    #[must_use]
    pub fn label(&self, offered: &Offered) -> String {
        let phrase = offered.verb.label();
        match offered.snoozes.map(lasting) {
            Some(lasts) if offered.verb == Verb::Snooze => self.render(
                phrase,
                &context! { lasts => lasts.to_string() },
                messages::snooze_button(&lasts),
            ),
            _ => self.plain(phrase),
        }
    }

    /// How a post's buttons are pressed by a reply giving one of
    /// `commands`, each escaped for Markdown.
    #[must_use]
    pub fn act_commands(&self, commands: &[String]) -> String {
        let commands = commands
            .iter()
            .map(|command| escaped(command))
            .collect::<Vec<_>>()
            .join(", ");
        self.render(
            Phrase::ActCommands,
            &context! { commands => &commands },
            messages::act_commands(&commands),
        )
    }

    /// How the button `label` of an answer is pressed by a reply giving
    /// `command`, each escaped for Markdown.
    #[must_use]
    pub fn reply_button(&self, label: &str, command: &str) -> String {
        let (label, command) = (escaped(label), escaped(command));
        self.render(
            Phrase::ReplyButton,
            &context! { label => &label, command => &command },
            messages::reply_button(&label, &command),
        )
    }

    /// What `doing` will do, its values written as `written` writes text:
    /// escaped for Markdown, or as they are for a platform's plain text.
    #[must_use]
    pub fn acting(&self, doing: &Doing, written: fn(&str) -> String) -> String {
        let job = doing.job.as_deref().map(written);
        let lasts = lasting(doing.snoozes.unwrap_or_default());
        let phrase = doing.verb.will();
        let own = match doing.verb {
            Verb::Rerun => messages::rerun_will(job.as_deref().unwrap_or_default()),
            Verb::Snooze => messages::snooze_will(&lasts),
            Verb::Queue => messages::queue_will(),
            Verb::Dequeue => messages::dequeue_will(),
            Verb::Review => messages::approve_will(),
        };
        let values = context! { job => &job, lasts => doing.snoozes.map(|_| lasts.to_string()) };
        let will = self.worded(phrase, &values, own);
        let repository = written(&doing.repository);
        let head = doing.head.as_deref().map(|head| written(short_head(head)));
        self.render(
            Phrase::Acting,
            &context! { repository => &repository, number => doing.number, head => &head, will => will.to_string() },
            messages::acting(
                &repository,
                doing.number,
                head.as_deref().unwrap_or_default(),
                &will,
            ),
        )
    }

    /// What `doing` did, a snooze lasting until `until`.
    fn done(&self, doing: &Doing, until: Option<Timestamp>) -> Message<'static> {
        let repository = escaped(&doing.repository);
        let number = doing.number;
        let job = doing.job.as_deref().map(escaped);
        let until = until.map(|until| until.to_string());
        let own = match doing.verb {
            Verb::Rerun => messages::reran(job.as_deref().unwrap_or_default(), &repository, number),
            Verb::Snooze => {
                messages::snoozed(&repository, number, until.as_deref().unwrap_or_default())
            }
            Verb::Queue => messages::queued(&repository, number),
            Verb::Dequeue => messages::dequeued(&repository, number),
            Verb::Review => messages::approved(&repository, number),
        };
        let values =
            context! { repository => &repository, number => &number, job => &job, until => &until };
        self.worded(doing.verb.did(), &values, own).into_owned()
    }

    /// The line `doing`'s step, done until `until` where it lasts, is told
    /// in: pressed by `login`, or by someone where it names none
    /// (ADR-0108).
    #[must_use]
    pub fn told(&self, doing: &Doing, until: Option<Timestamp>, login: Option<&str>) -> String {
        let by = login.map_or_else(
            || self.worded(Phrase::Someone, &context! {}, messages::someone()),
            |login| as_worded(escaped(login)),
        );
        let did = self.done(doing, until);
        self.render(
            Phrase::Told,
            &context! { did => did.to_string(), by => by.to_string() },
            messages::told(&did, &by),
        )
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
        let route = escaped(route);
        let values = context! { route => &route };
        (
            self.render(Phrase::TestTitle, &values, messages::test_title()),
            self.render(Phrase::TestBody, &values, messages::test_body(&route)),
        )
    }

    /// What a press of the subscribe button is answered with at once.
    #[must_use]
    pub fn pressed(&self) -> String {
        self.plain(Phrase::Pressed)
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
            Unchosen::Nothing => self.plain(Phrase::Nothing),
            Unchosen::Many(known) => {
                let projects = listed(known);
                self.render(
                    Phrase::Many,
                    &context! { projects => &projects },
                    messages::many(&projects),
                )
            }
            Unchosen::Unknown { named, known } => {
                let (named, projects) = (escaped(named), listed(known));
                self.render(
                    Phrase::Unknown,
                    &context! { named => &named, projects => &projects },
                    messages::unknown(&named, &projects),
                )
            }
        }
    }

    /// `phrase`, one that takes no values.
    fn plain(&self, phrase: Phrase) -> String {
        self.templated(phrase, &context! {})
            .unwrap_or_else(|| phrase.fixed().unwrap_or_default().to_owned())
    }

    /// `phrase` as the config words it, given `values`, or as herald's
    /// `own` message says it.
    fn render(&self, phrase: Phrase, values: &minijinja::Value, own: Message<'_>) -> String {
        self.worded(phrase, values, own).to_string()
    }

    /// The same, as a message another is said with.
    fn worded<'m>(
        &self,
        phrase: Phrase,
        values: &minijinja::Value,
        own: Message<'m>,
    ) -> Message<'m> {
        match self.templated(phrase, values) {
            Some(text) => as_worded(text),
            None => own,
        }
    }

    /// `phrase` as the config words it, given `values`: nothing where it
    /// words none, or one that cannot be rendered.
    fn templated(&self, phrase: Phrase, values: &minijinja::Value) -> Option<String> {
        let text = self.worded.get(&phrase)?;
        environment().render_str(text, values).ok()
    }
}

/// `text`, in the operator's own words or a login, as a message another is
/// said with.
const fn as_worded(text: String) -> Message<'static> {
    Message::new("chat.worded", text)
}

/// Whether something is asked for, as the messages that hand a token over
/// choose by it.
const fn asked(wanted: bool) -> Name {
    Name::of(if wanted { "yes" } else { "no" })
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
