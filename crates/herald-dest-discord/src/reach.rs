use herald_core::{ActLine, Announcement, Chore, Delivery, Entry, Profile, Sent, Step};
use herald_kinds::{Audience, Probe, Probing, Reach, Signing, Telling};
use herald_ports::{Base, Boxed, DynMarkers, Unread};
use lunarlight_http::{DynHttp, Response};
use serde_json::Value;

use crate::discord::Discord;
use crate::markers::DiscordMarkers;
use crate::permissions::Needs;
use crate::read::json;

impl Reach for Discord {
    fn profile(&self) -> Profile {
        Self::profile(self)
    }

    fn parts(&self, announcement: &Announcement, delivery: &Delivery) -> u32 {
        Self::parts(self, announcement, delivery)
    }

    fn base(&self) -> Base<'_> {
        Base::At(Self::api(self))
    }

    fn send<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        _: Signing<'a>,
        step: &'a Step,
        announcement: &'a Announcement,
        delivery: &'a Delivery,
        entry: &'a Entry,
    ) -> Boxed<'a, Result<Sent, Unread>> {
        Box::pin(async move { Self::send(self, http, step, announcement, delivery, entry).await })
    }

    fn housekeep<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        chore: Chore,
        thread: &'a str,
    ) -> Boxed<'a, Result<Sent, Unread>> {
        Box::pin(async move { Self::housekeep(self, http, chore, thread).await })
    }

    fn tell<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        telling: Telling<'a>,
    ) -> Option<Boxed<'a, Result<Sent, Unread>>> {
        let token = self.credential.bot()?;
        match telling.line {
            ActLine::Thread | ActLine::Reply => Some(Box::pin(async move {
                crate::tell::told(self, token, http, &telling).await
            })),
            ActLine::Channel | ActLine::None => None,
        }
    }

    fn posts<'a>(&'a self, http: &'a dyn DynHttp) -> Box<dyn DynMarkers + Send + 'a> {
        Box::new(DiscordMarkers::new(self, http))
    }

    fn audience<'a>(&'a self, http: &'a dyn DynHttp) -> Boxed<'a, Audience> {
        Box::pin(async move { crate::audience::audience(self, http).await })
    }

    fn keeps_edits(&self) -> bool {
        false
    }

    fn declines(&self, answer: &Response) -> bool {
        json(answer).get("code").is_some_and(Value::is_u64)
    }

    fn probe<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        delivery: &'a Delivery,
        probing: Probing<'a>,
    ) -> Boxed<'a, Vec<Probe>> {
        let needs = Needs {
            delivery,
            recorded: probing.recorded,
            now: probing.now,
        };
        Box::pin(async move { crate::probe::probe(self, http, needs).await })
    }
}
