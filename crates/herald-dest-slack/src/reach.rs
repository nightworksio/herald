use std::future::ready;

use herald_core::{Announcement, Chore, Delivery, Entry, Profile, Sent, Step};
use herald_kinds::{Audience, Probe, Probing, Reach, Signing, Telling};
use herald_ports::{Answering as _, Base, Boxed, DynMarkers, Unread};
use lunarlight_http::{DynHttp, Response};
use serde_json::Value;

use crate::markers::SlackMarkers;
use crate::read::{json, read, text};
use crate::request::{cannot, told};
use crate::slack::{Slack, UNSETTLED};

impl Reach for Slack {
    fn profile(&self) -> Profile {
        Self::profile(self)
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
        _: &'a Delivery,
        entry: &'a Entry,
    ) -> Boxed<'a, Result<Sent, Unread>> {
        Box::pin(async move { Self::send(self, http, step, announcement, entry).await })
    }

    fn housekeep<'a>(
        &'a self,
        _: &'a dyn DynHttp,
        _: Chore,
        _: &'a str,
    ) -> Boxed<'a, Result<Sent, Unread>> {
        Box::pin(ready(Ok(Sent::Refused(
            cannot("archive or lock a thread").to_string(),
        ))))
    }

    fn tell<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        telling: Telling<'a>,
    ) -> Option<Boxed<'a, Result<Sent, Unread>>> {
        let request = told(self, &telling)?;
        Some(Box::pin(async move {
            Ok(read(&http.answer(request).await?, self.waits))
        }))
    }

    fn posts<'a>(&'a self, http: &'a dyn DynHttp) -> Box<dyn DynMarkers + 'a> {
        Box::new(SlackMarkers::new(self, http))
    }

    fn audience<'a>(&'a self, http: &'a dyn DynHttp) -> Boxed<'a, Audience> {
        Box::pin(async move { crate::audience::audience(self, http).await })
    }

    fn keeps_edits(&self) -> bool {
        false
    }

    fn declines(&self, answer: &Response) -> bool {
        let said = json(answer);
        said.get("ok").and_then(Value::as_bool) == Some(false)
            && text(&said, "error").is_some_and(|error| !UNSETTLED.contains(&error))
    }

    fn probe<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        delivery: &'a Delivery,
        _: Probing<'a>,
    ) -> Boxed<'a, Vec<Probe>> {
        Box::pin(async move { crate::probe::probe(self, http, delivery).await })
    }
}
