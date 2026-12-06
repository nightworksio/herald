use herald_core::{
    PinLookups, ReadBack, SecretRef, Subscribe, Symbols, WaitOptions, bot_or_webhook,
};

use crate::domain::Domain;
use crate::slack::SLACK;

use crate::interactions::Interactions;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How a Slack destination is reached, as `[destinations.*]` writes it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DestinationOptions {
    /// The secret holding a bot token (`xoxb-…`). A bot threads, pins and
    /// reads back its posts.
    pub token: Option<SecretRef>,
    /// The secret holding an incoming webhook's URL. A webhook only posts.
    pub webhook: Option<SecretRef>,
    /// Another base URL for Slack's API, such as a recorded-fixture server.
    pub api: Option<String>,
    /// The Slack the workspace lives on: `slack.com`, Slack's own and an
    /// Enterprise Grid's, where unset, or `slack-gov.com` for Slack's government cloud.
    pub domain: Option<Domain>,
    /// The workspace's id, such as `T0123456789`, where the token is an
    /// Enterprise Grid org-wide app's: each Web API call names it.
    pub team: Option<String>,
    /// The Enterprise Grid organization's id, such as `E0123456789`, where
    /// the app is installed on the organization or on one of its
    /// workspaces: a press of a button that acts is then taken only from
    /// that organization, and from the workspace `team` names where the
    /// press names the workspace the app is installed on.
    pub enterprise: Option<String>,
    /// How it takes commands, where it takes any.
    pub interactions: Option<Interactions>,
    /// How many pages of its own posts it reads back for their markers,
    /// from 1 to 20; 5 where unset.
    pub read_back: Option<ReadBack>,
    /// How many of its own pins it looks up, one request each, as it finds
    /// a route's earlier pins, from 1 to 100; 25 where unset.
    pub pin_lookups: Option<PinLookups>,
    /// The characters its posts write where its markup has none: a task
    /// done and to do, a rule and a text list's bullet.
    pub symbols: Option<Symbols>,
    /// How long it waits before sending again where Slack answers that it
    /// is unwell or limited and names no wait.
    pub waits: Option<WaitOptions>,
    /// How a private channel an Enterprise Grid organization shares with
    /// its other workspaces counts before an advisories section is sent
    /// there: as public, since members of every workspace of the
    /// organization may be in it (`public`, where unset), or as private
    /// (`private`), where the operator accepts that whole organization as
    /// its audience.
    pub org_shared: Option<OrgShared>,
}

/// How a private channel shared across an Enterprise Grid organization
/// counts before an advisories section is sent there (ADR-0067).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum OrgShared {
    /// As private: the operator accepts every workspace of the organization
    /// as its audience.
    Private,
    /// As public: members of any workspace of the organization may be in it.
    #[default]
    Public,
}

impl DestinationOptions {
    /// Whether its workspace id and its organization's id, where it names
    /// them, are written as Slack writes them.
    ///
    /// # Errors
    ///
    /// When `team` is not a T followed by letters and digits, or
    /// `enterprise` not an E followed by them.
    pub fn team(&self) -> Result<(), String> {
        match (&self.team, &self.enterprise) {
            (Some(team), _) if !slack_id('T', team) => Err(format!(
                "\"{team}\" is not a workspace id; give the workspace's id, a T and its letters and digits, such as \"T0123456789\""
            )),
            (_, Some(enterprise)) if !slack_id('E', enterprise) => Err(format!(
                "\"{enterprise}\" is not an organization id; give the Enterprise Grid organization's id, an E and its letters and digits, such as \"E0123456789\""
            )),
            _ => Ok(()),
        }
    }

    /// Whether the destination posts as a bot, or else through a webhook.
    ///
    /// # Errors
    ///
    /// When it names neither a token nor a webhook, or both.
    pub fn bot(&self) -> Result<bool, String> {
        bot_or_webhook(SLACK, self.token.as_ref(), self.webhook.as_ref())
    }
}

/// What a route says about Slack alone.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RouteOptions {
    /// The channel's id, such as `C0123456789`, which the bot has joined. A
    /// bot needs one; a webhook posts where it was made.
    pub channel: Option<String>,
    /// How the route offers subscribing, where it mentions its subscribers.
    pub subscribe: Option<Subscribe>,
}

impl RouteOptions {
    /// Whether the channel, where one is given, is written as a channel id.
    ///
    /// # Errors
    ///
    /// When it is not, naming the fix.
    pub fn check(&self) -> Result<(), String> {
        match &self.channel {
            Some(channel) if !channel_id(channel) => Err(format!(
                "\"{channel}\" is not a channel id; give the channel's id, such as \"C0123456789\", from its details"
            )),
            _ => Ok(()),
        }
    }
}

fn channel_id(channel: &str) -> bool {
    channel.strip_prefix(['C', 'G', 'D']).is_some_and(|rest| {
        rest.len() >= 8
            && rest
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
    })
}

/// Whether `id` is written as a Slack id of the kind `first` starts: it and
/// at least two capital letters or digits.
fn slack_id(first: char, id: &str) -> bool {
    id.strip_prefix(first).is_some_and(|rest| {
        rest.len() >= 2
            && rest
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
    })
}

/// The workspace id standing in for the config's `n`th placeholder
/// (ADR-0006).
pub(crate) fn team_stand_in(n: usize) -> String {
    format!("T{}", herald_kinds::digits(n, STAND_IN_DIGITS))
}

/// The organization id standing in for the config's `n`th placeholder
/// (ADR-0006).
pub(crate) fn enterprise_stand_in(n: usize) -> String {
    format!("E{}", herald_kinds::digits(n, STAND_IN_DIGITS))
}

/// The channel id standing in for the config's `n`th placeholder
/// (ADR-0006).
pub(crate) fn channel_stand_in(n: usize) -> String {
    format!("C{}", herald_kinds::digits(n, STAND_IN_DIGITS))
}

/// How many digits follow a stand-in id's letter, as many as Slack writes.
const STAND_IN_DIGITS: usize = 10;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_stand_in_is_an_id_as_slack_writes_one() {
        for n in [0, 41, 99_999] {
            assert!(slack_id('T', &team_stand_in(n)));
            assert!(slack_id('E', &enterprise_stand_in(n)));
            assert!(channel_id(&channel_stand_in(n)));
        }
    }

    fn team(team: &str) -> Result<(), String> {
        serde_json::from_value::<DestinationOptions>(serde_json::json!({ "team": team }))
            .unwrap()
            .team()
    }

    #[test]
    fn a_workspace_is_named_by_its_id() {
        for written in ["T0123456789", "T01", "TAB"] {
            assert_eq!(team(written), Ok(()), "{written}");
        }
        let unnamed: DestinationOptions = serde_json::from_str("{}").unwrap();
        assert_eq!(unnamed.team(), Ok(()));
        for written in ["T", "T0", "t0123456789", "T01x", "X0123456789", "T01-2"] {
            assert_eq!(
                team(written),
                Err(format!(
                    "\"{written}\" is not a workspace id; give the workspace's id, a T and its letters and digits, such as \"T0123456789\""
                )),
                "{written}"
            );
        }
    }

    #[test]
    fn an_organization_is_named_by_its_id() {
        let enterprise = |enterprise: &str| {
            serde_json::from_value::<DestinationOptions>(
                serde_json::json!({ "team": "T0123456789", "enterprise": enterprise }),
            )
            .unwrap()
            .team()
        };
        for written in ["E0123456789", "E01", "EAB"] {
            assert_eq!(enterprise(written), Ok(()), "{written}");
        }
        for written in ["E", "E0", "e0123456789", "E01x", "T0123456789", "E01-2"] {
            assert_eq!(
                enterprise(written),
                Err(format!(
                    "\"{written}\" is not an organization id; give the Enterprise Grid organization's id, an E and its letters and digits, such as \"E0123456789\""
                )),
                "{written}"
            );
        }
    }
}
