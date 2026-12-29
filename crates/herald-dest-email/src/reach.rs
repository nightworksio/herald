use std::future::ready;

use herald_core::{
    Announcement, Candidate, Chore, Declined, Delivery, Entry, Profile, Sent, State, Step,
};
use herald_kinds::{Audience, Probe, Probing, Reach, Signing, UnreadPosts};
use herald_ports::{Base, Boxed, DynMarkers, Unread};
use lunarlight_http::{DynHttp, Response};
use lunarlight_socket::Dial;

use crate::email::{EMAIL, Email, UNCHECKED};

/// The thread the post of `entry` landed in, where it names one.
fn threaded(entry: &Entry) -> Option<&str> {
    entry
        .records
        .iter()
        .find_map(|record| match (&record.step, &record.state) {
            (Step::Post, State::Landed { facts }) => facts.thread.as_deref(),
            _ => None,
        })
}

/// Why herald reads back no message it mailed.
const UNREAD: &str = "a message mailed cannot be read back";

impl Reach for Email {
    fn profile(&self) -> Profile {
        Self::profile(self)
    }

    fn fits(&self, candidate: Candidate<'_>) -> bool {
        Self::fits(self, candidate)
    }

    fn base(&self) -> Base<'_> {
        Self::base(self)
    }

    fn streams_to(&self) -> Option<Dial> {
        self.carrier().streams_to()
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
        Box::pin(Self::send(
            self,
            http,
            step,
            announcement,
            signing,
            threaded(entry),
        ))
    }

    fn housekeep<'a>(
        &'a self,
        _: &'a dyn DynHttp,
        _: Chore,
        _: &'a str,
    ) -> Boxed<'a, Result<Sent, Unread>> {
        Box::pin(ready(Ok(Sent::Refused(
            Declined::Cannot {
                platform: EMAIL,
                what: "archive or lock a thread",
            }
            .to_string(),
        ))))
    }

    fn posts<'a>(&'a self, _: &'a dyn DynHttp) -> Box<dyn DynMarkers + Send + 'a> {
        Box::new(UnreadPosts(UNREAD))
    }

    fn audience<'a>(&'a self, _: &'a dyn DynHttp) -> Boxed<'a, Audience> {
        Box::pin(ready(Audience::Unread(UNCHECKED.to_owned())))
    }

    fn keeps_edits(&self) -> bool {
        true
    }

    fn declines(&self, answer: &Response) -> bool {
        self.carrier().declines(answer)
    }

    fn probe<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        _: &'a Delivery,
        probing: Probing<'a>,
    ) -> Boxed<'a, Vec<Probe>> {
        Box::pin(Email::probe(self, http, probing))
    }
}
