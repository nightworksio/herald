use std::future::ready;

use herald_chat::settled;
use herald_core::{ActLine, Announcement, Chore, Delivery, Entry, Profile, Sent, Step};
use herald_kinds::{Audience, Probe, Probing, Reach, Signing, Telling};
use herald_ports::{Answering as _, Base, Boxed, DynMarkers, Unread};
use lunarlight_http::{DynHttp, Response};

use crate::asked::{cannot, landed};
use crate::markers::MatrixMarkers;
use crate::matrix::Matrix;
use crate::read::{json, text};
use crate::request::told;
use crate::target::placed;

impl Reach for Matrix {
    fn profile(&self) -> Profile {
        Self::profile(self)
    }

    fn parts(&self, announcement: &Announcement, _: &Delivery) -> u32 {
        Self::parts(self, announcement)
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
        if telling.line != ActLine::Thread {
            return None;
        }
        let telling = async move {
            let target = placed(self)?;
            let response = http.answer(told(&target, &telling)?).await?;
            Ok(landed(&target, &response, self.waits))
        };
        Some(Box::pin(async move { settled(telling.await) }))
    }

    fn posts<'a>(&'a self, http: &'a dyn DynHttp) -> Box<dyn DynMarkers + Send + 'a> {
        Box::new(MatrixMarkers::new(self, http))
    }

    fn audience<'a>(&'a self, http: &'a dyn DynHttp) -> Boxed<'a, Audience> {
        Box::pin(async move { crate::audience::audience(self, http).await })
    }

    fn keeps_edits(&self) -> bool {
        true
    }

    fn declines(&self, answer: &Response) -> bool {
        text(&json(answer), "errcode").is_some()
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
