use std::future::ready;

use herald_core::{Announcement, Chore, Declined, Delivery, Entry, Profile, Sent, Step};
use herald_kinds::{Audience, Probe, Probing, Reach, Signing, Telling, UNREAD, UnreadPosts};
use herald_ports::{Base, Boxed, DynMarkers, Unread};
use lunarlight_http::{DynHttp, Response};

use crate::teams::{TEAMS, Teams, UNCHECKED, Way, unaddressed};

/// What doctor `--online` says of a webhook it cannot ask without posting.
const UNASKED: &str = "a Workflows webhook cannot be asked whether it takes its URL without posting to it; herald doctor --online --post posts one test message there";

impl Reach for Teams {
    fn profile(&self) -> Profile {
        Self::profile(self)
    }

    fn parts(&self, announcement: &Announcement, _: &Delivery) -> u32 {
        Self::parts(self, announcement)
    }

    fn base(&self) -> Base<'_> {
        Self::base(self)
    }

    fn send<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        signing: Signing<'a>,
        step: &'a Step,
        announcement: &'a Announcement,
        _: &'a Delivery,
        entry: &'a Entry,
    ) -> Boxed<'a, Result<Sent, Unread>> {
        Box::pin(
            async move { Self::send(self, http, (step, announcement, entry), signing.now).await },
        )
    }

    fn housekeep<'a>(
        &'a self,
        _: &'a dyn DynHttp,
        _: Chore,
        _: &'a str,
    ) -> Boxed<'a, Result<Sent, Unread>> {
        Box::pin(ready(Ok(Sent::Refused(
            Declined::Cannot {
                platform: TEAMS,
                what: "archive or lock a thread",
            }
            .to_string(),
        ))))
    }

    fn tell<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        telling: Telling<'a>,
    ) -> Option<Boxed<'a, Result<Sent, Unread>>> {
        let Way::Bot(bot) = &self.way else {
            return None;
        };
        let request = bot.told(&telling)?;
        Some(Box::pin(async move {
            bot.posted(http, request, (telling.now, self.waits)).await
        }))
    }

    fn posts<'a>(&'a self, _: &'a dyn DynHttp) -> Box<dyn DynMarkers + Send + 'a> {
        Box::new(UnreadPosts(UNREAD))
    }

    fn audience<'a>(&'a self, _: &'a dyn DynHttp) -> Boxed<'a, Audience> {
        Box::pin(ready(Audience::Unread(UNCHECKED.to_owned())))
    }

    fn keeps_edits(&self) -> bool {
        matches!(self.way, Way::Bot(_))
    }

    fn declines(&self, answer: &Response) -> bool {
        matches!(self.way, Way::Bot(_)) && crate::bot::declines(answer)
    }

    fn probe<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        _: &'a Delivery,
        _: Probing<'a>,
    ) -> Boxed<'a, Vec<Probe>> {
        Box::pin(async move {
            match &self.way {
                Way::Bot(bot) => bot.probe(http).await,
                Way::Webhook {
                    webhook, origin, ..
                } => vec![match origin {
                    Some(_) => Probe::Said(UNASKED.to_owned()),
                    None => Probe::Credential(unaddressed(webhook)),
                }],
            }
        })
    }
}
