use std::future::ready;

use herald_core::{Announcement, Chore, Delivery, Entry, Profile, Sent, Step};
use herald_kinds::{Audience, Probe, Probing, Reach, Signing, Telling};
use herald_ports::{Base, Boxed, DynHttp, DynMarkers, Erased, Http as _, HttpError, Response};

use crate::markers::MatrixMarkers;
use crate::matrix::Matrix;
use crate::read::{json, read, text};
use crate::request::{cannot, told};

impl Reach for Matrix {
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
    ) -> Boxed<'a, Result<Sent, HttpError>> {
        Box::pin(async move { Self::send(self, &Erased(http), step, announcement, entry).await })
    }

    fn housekeep<'a>(
        &'a self,
        _: &'a dyn DynHttp,
        _: Chore,
        _: &'a str,
    ) -> Boxed<'a, Result<Sent, HttpError>> {
        Box::pin(ready(Ok(Sent::Refused(
            cannot("archive or lock a thread").to_string(),
        ))))
    }

    fn tell<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        telling: Telling<'a>,
    ) -> Option<Boxed<'a, Result<Sent, HttpError>>> {
        let request = told(self, &telling)?;
        Some(Box::pin(async move {
            match request {
                Ok(request) => Ok(read(self, &Erased(http).send(request).await?)),
                Err(declined) => Ok(Sent::Refused(declined.to_string())),
            }
        }))
    }

    fn posts<'a>(&'a self, http: &'a dyn DynHttp) -> Box<dyn DynMarkers + 'a> {
        Box::new(MatrixMarkers::new(self, Erased(http)))
    }

    fn audience<'a>(&'a self, http: &'a dyn DynHttp) -> Boxed<'a, Audience> {
        Box::pin(async move { crate::audience::audience(self, &Erased(http)).await })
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
        Box::pin(async move { crate::probe::probe(self, &Erased(http), delivery).await })
    }
}
