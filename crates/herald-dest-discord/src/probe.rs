//! What Discord says of a destination's credential and of each route's
//! channel, asked with nothing posted (ADR-0002).

use herald_kinds::{Audience, Probe};
use herald_ports::{Answered as _, Answering as _, Credential};
use lunarlight_http::{Http, Method};
use lunarlight_secret::{Secret, SecretText};
use serde::Deserialize;

use crate::audience::Placed;
use crate::discord::{DISCORD, Discord};
use crate::permissions::{Needs, lacking};
use crate::request::bare;
use crate::target::placed;

/// The bot, as Discord answers for its token.
#[derive(Deserialize)]
struct Bot {
    id: String,
}

/// What Discord says of `discord`'s credential and, for a bot, of its
/// route's channel and of the permissions a route of `needs` needs there,
/// asked through `http`.
pub(crate) async fn probe<H: Http + ?Sized>(
    discord: &Discord,
    http: &H,
    needs: Needs<'_>,
) -> Vec<Probe> {
    let credential = &discord.credential;
    let asked = match credential {
        Credential::Bot(_) => SecretText::plain(format!("{}/users/@me", discord.api)),
        Credential::Webhook(url) => SecretText::secret(url.clone()),
    };
    let answer = http
        .answer(bare(Method::Get, asked, credential.bot()))
        .await;
    let taken = Probe::credential(DISCORD, &answer);
    let mut probes = vec![taken];
    if let (Some(Probe::Taken), Credential::Bot(token), Some(channel)) =
        (probes.first(), credential, &discord.route.channel)
    {
        let bot = answer
            .ok()
            .and_then(|answer| serde_json::from_slice::<Bot>(answer.whole()).ok());
        probes.extend(channelled(discord, http, (token, channel, bot), needs).await);
    }
    probes
}

/// What Discord says, asked through `http`, of the route's channel
/// `channel`, of what the bot `bot`, whose token is `token`, may do there of
/// what `needs` asks, and of who may view it.
async fn channelled<H: Http + ?Sized>(
    discord: &Discord,
    http: &H,
    (token, channel, bot): (&Secret<String>, &str, Option<Bot>),
    needs: Needs<'_>,
) -> Vec<Probe> {
    let asked = placed(discord, token, channel).and_then(|target| Ok((target.guild()?, target)));
    let (request, target) = match asked {
        Ok(asked) => asked,
        Err(untaken) => {
            return vec![Probe::Route {
                key: Some("channel"),
                why: untaken.to_string(),
            }];
        }
    };
    let answer = http.answer(request).await;
    let unseen = Probe::route(DISCORD, Some("channel"), &answer, &|status| {
        format!(
            "the bot cannot see the channel {channel}, as Discord answered {status}; add the bot to the server and give it View Channel and Send Messages there"
        )
    });
    let answer = match (unseen, answer) {
        (None, Ok(answer)) => answer,
        (unseen, _) => return unseen.into_iter().collect(),
    };
    let unchecked = |why: &str| {
        Probe::Said(format!(
            "herald does not check the bot's permissions in the channel: {why}"
        ))
    };
    let placed = Placed::within(http, target, answer).await;
    let mut probes = match (&placed, &bot) {
        (Ok(placed), Some(bot)) => lacking(discord, http, (&bot.id, placed), needs).await,
        (Ok(_), None) => vec![unchecked("Discord did not say who the bot is")],
        (Err(untaken), _) => vec![unchecked(&untaken.to_string())],
    };
    let audience = match placed {
        Ok(placed) => placed.audience(discord, http).await,
        Err(untaken) => Audience::Unread(untaken.to_string()),
    };
    match audience {
        Audience::Private => {}
        Audience::Public(why) => probes.push(Probe::Public(why)),
        Audience::Unread(why) => probes.push(Probe::Said(format!(
            "herald withholds advisories sections from this channel: {why}"
        ))),
    }
    probes
}
