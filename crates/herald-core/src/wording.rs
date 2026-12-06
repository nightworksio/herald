use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::fmt::strtime;
use minijinja::{Environment, UndefinedBehavior, context};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::bounds::Sandbox;
use crate::escaping::safe_url;
use crate::interact::{Command, Doing, Said, Unchosen};
use crate::kind::{CHANGELOG_LINK, ENTRY_LINK, RELEASE_LINK};
use crate::markup::escaped;
use crate::offer::{Offered, in_words, short_head};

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
            Self::RerunButton => "Re-run",
            Self::SnoozeButton => "Snooze {{ lasts }}",
            Self::QueueButton => "Queue",
            Self::DequeueButton => "Dequeue",
            Self::ConfirmButton => "Confirm",
            Self::CancelButton => "Cancel",
            Self::DoneButton => "Done",
            Self::ConfirmTitle => "Act on the forge?",
            Self::RerunWill => "re-run its failed job {{ job }} once",
            Self::SnoozeWill => "snooze its nudges for {{ lasts }}",
            Self::QueueWill => "add it to the merge queue",
            Self::DequeueWill => "take it out of the merge queue",
            Self::ApproveWill => "approve it in your name",
            Self::Acting => {
                "{{ repository }}#{{ number }}{% if head %} at {{ head }}{% endif %}: herald will {{ will }}."
            }
            Self::SignIn => {
                "Sign in at {{ page }} with the code {{ code }} within {{ lasts }}, then press Done."
            }
            Self::Unfinished => {
                "You have not finished signing in yet; finish, then press Done again."
            }
            Self::Unsigned => "No sign-in of yours is in hand; press the post's button again.",
            Self::Differs => {
                "You signed in as {{ login }}, not as the person herald knows you as; nothing was done."
            }
            Self::InHand => "This was pressed already, and its work is in hand.",
            Self::Refused => "Nothing was done: {{ reason }}.",
            Self::HandOverPage => {
                "herald holds no Approve token of yours for {{ source }}. Make a fine-grained personal access token at GitLab holding Merge Request: Approve on the projects you choose{% if whose %}, User: Read{% endif %}{% if expiry %}, Personal Access Token: Read{% endif %}, and give it at {{ page }}, which takes one token until {{ until }}; never send it in chat. Then press Review again."
            }
            Self::HandOverOperator => {
                "herald holds no Approve token of yours for {{ source }}. Make a fine-grained personal access token at GitLab holding Merge Request: Approve on the projects you choose{% if whose %}, User: Read{% endif %}{% if expiry %}, Personal Access Token: Read{% endif %}, and ask the operator to store it with herald approve-token store --source {{ source }} --person {{ person }}; never send it in chat."
            }
            Self::Unowned => {
                "GitLab named {{ approvers }} as approving with your stored token, not you, so herald deleted it; revoke it at GitLab and hand over one of your own."
            }
            Self::TokenEnds => {
                "Your stored Approve token ends at {{ ends }}; hand over a new one before then."
            }
            Self::Reran => "The job {{ job }} of {{ repository }}#{{ number }} is re-run.",
            Self::Snoozed => {
                "The nudges of {{ repository }}#{{ number }} are snoozed until {{ until }}."
            }
            Self::Queued => {
                "{{ repository }}#{{ number }} is queued: the merge queue takes it in at its next read."
            }
            Self::Dequeued => {
                "{{ repository }}#{{ number }} is dequeued: the merge queue takes it out at its next read."
            }
            Self::Approved => "{{ repository }}#{{ number }} is approved in your name.",
            Self::ActCommands => "To act on it, reply to this post with {{ commands }}.",
            Self::ReplyButton => "To press {{ label }}, reply to this message with {{ command }}.",
            Self::Told => "{{ did }} Pressed by {{ by }}.",
            Self::Someone => "a maintainer",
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
            Said::Confirming(doing) => self.acting(doing, escaped),
            Said::SigningIn {
                doing,
                page,
                code,
                lasts,
            } => {
                let sign_in = self.render(
                    Phrase::SignIn,
                    &context! { page => safe_url(page), code => escaped(code), lasts => in_words(*lasts) },
                );
                match doing {
                    Some(doing) => format!("{} {sign_in}", self.acting(doing, escaped)),
                    None => sign_in,
                }
            }
            Said::Unfinished => self.render(Phrase::Unfinished, &context! {}),
            Said::Unsigned => self.render(Phrase::Unsigned, &context! {}),
            Said::Differs(login) => {
                self.render(Phrase::Differs, &context! { login => escaped(login) })
            }
            Said::InHand => self.render(Phrase::InHand, &context! {}),
            Said::Refused(reason) => {
                self.render(Phrase::Refused, &context! { reason => escaped(reason) })
            }
            Said::Done(doing, until) => self.done(doing, *until),
            Said::HandOverPage {
                source,
                page,
                until,
                expiry,
                whose,
            } => self.render(
                Phrase::HandOverPage,
                &context! { source => escaped(source), page => safe_url(page), until => until.to_string(), expiry, whose },
            ),
            Said::HandOverOperator {
                source,
                person,
                expiry,
                whose,
            } => self.render(
                Phrase::HandOverOperator,
                &context! { source => escaped(source), person => escaped(person), expiry, whose },
            ),
            Said::Unowned(approvers) => self.render(
                Phrase::Unowned,
                &context! { approvers => escaped(&approvers.join(", ")) },
            ),
            Said::TokenEnds(ends) => {
                self.render(Phrase::TokenEnds, &context! { ends => ends.to_string() })
            }
        }
    }

    /// The label of `offered`'s button: its verb's, a snooze's naming its
    /// length in words.
    #[must_use]
    pub fn label(&self, offered: &Offered) -> String {
        let lasts = offered.snoozes.map(in_words).unwrap_or_default();
        self.render(offered.verb.label(), &context! { lasts })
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
        self.render(Phrase::ActCommands, &context! { commands })
    }

    /// How the button `label` of an answer is pressed by a reply giving
    /// `command`, each escaped for Markdown.
    #[must_use]
    pub fn reply_button(&self, label: &str, command: &str) -> String {
        self.render(
            Phrase::ReplyButton,
            &context! { label => escaped(label), command => escaped(command) },
        )
    }

    /// What `doing` will do, its values written as `written` writes text:
    /// escaped for Markdown, or as they are for a platform's plain text.
    #[must_use]
    pub fn acting(&self, doing: &Doing, written: fn(&str) -> String) -> String {
        let will = self.render(
            doing.verb.will(),
            &context! {
                job => doing.job.as_deref().map(written),
                lasts => doing.snoozes.map(in_words),
            },
        );
        self.render(
            Phrase::Acting,
            &context! {
                repository => written(&doing.repository),
                number => doing.number,
                head => doing.head.as_deref().map(|head| written(short_head(head))),
                will,
            },
        )
    }

    /// What `doing` did, a snooze lasting until `until`.
    fn done(&self, doing: &Doing, until: Option<Timestamp>) -> String {
        self.render(
            doing.verb.did(),
            &context! {
                repository => escaped(&doing.repository),
                number => doing.number,
                job => doing.job.as_deref().map(escaped),
                until => until.map(|until| until.to_string()),
            },
        )
    }

    /// The line `doing`'s step, done until `until` where it lasts, is told
    /// in: pressed by `login`, or by someone where it names none
    /// (ADR-0108).
    #[must_use]
    pub fn told(&self, doing: &Doing, until: Option<Timestamp>, login: Option<&str>) -> String {
        let by = login.map_or_else(|| self.render(Phrase::Someone, &context! {}), escaped);
        self.render(
            Phrase::Told,
            &context! { did => self.done(doing, until), by },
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
