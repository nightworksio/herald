//! Whom herald posts to Slack as (ADR-0011): its bot, and the app the bot
//! belongs to, which each message it reads back as its own names.

use herald_chat::{Listed, Reading, Stopped};
use herald_core::{Sent, unreserved};
use lunarlight_chat::{Account, Found, Page, Target};
use lunarlight_http::{Http, Response};
use serde_json::Value;

use crate::read::{json, text};
use crate::request::get;
use crate::slack::Slack;
use crate::web_api::BOTS_INFO;

/// What is said where Slack names no bot for the token.
pub(crate) const UNNAMED: &str =
    "Slack did not say which bot the token is; give a bot token (xoxb-…)";
/// What is said where Slack names no app for the bot.
const UNAPPED: &str = "Slack did not say which app the bot belongs to";

/// The identity herald posts as: its bot, and the bot's app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Identity {
    pub(crate) account: Account,
    app: String,
}

/// The messages Slack's answer `read` lists: a channel's or a thread's, or
/// the pinned ones among a channel's pins.
fn messages(read: &Value) -> impl Iterator<Item = &Value> {
    let listed = |member: &str| {
        read.get(member)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
    };
    listed("messages").chain(listed("items").filter_map(|item| item.get("message")))
}

impl Identity {
    /// Whom `slack`'s bot token names, asked through `reading` of `target`
    /// once and kept.
    pub(crate) async fn of<H: Http + ?Sized>(
        slack: &Slack,
        reading: &Reading<'_, H>,
        target: &Target,
    ) -> Result<Self, Stopped> {
        let account = reading.account(target).await?;
        if let Some(app) = slack.app.get().cloned() {
            return Ok(Self { account, app });
        }
        let asked = get(
            slack,
            BOTS_INFO,
            &format!("bot={}", unreserved(account.id().unwrap_or_default())),
        );
        let app = reading
            .asked(asked, |response| {
                target.read(response)?;
                let read = json(response);
                let app = read.get("bot").and_then(|bot| text(bot, "app_id"));
                Ok(app.map(ToOwned::to_owned))
            })
            .await?
            .ok_or_else(|| Stopped::Told(Sent::Refused(UNAPPED.to_owned())))?;
        let app = slack.app.learn(app).clone();
        Ok(Self { account, app })
    }

    /// Those of `found`, the bot's messages read from `response`, that its
    /// app posted.
    pub(crate) fn own(
        &self,
        found: impl IntoIterator<Item = Found>,
        response: &Response,
    ) -> Vec<Found> {
        let read = json(response);
        let ours: Vec<&str> = messages(&read)
            .filter(|message| text(message, "app_id") == Some(self.app.as_str()))
            .filter_map(|message| text(message, "ts"))
            .collect();
        found
            .into_iter()
            .filter(|found| found.posted().id().is_some_and(|ts| ours.contains(&ts)))
            .collect()
    }

    /// `page`, read from `response`, holding what its own app posted alone.
    pub(crate) fn listed(&self, page: &Page, response: &Response) -> Listed {
        Listed {
            found: self.own(page.found().to_vec(), response),
            next: page.next().cloned(),
        }
    }
}
