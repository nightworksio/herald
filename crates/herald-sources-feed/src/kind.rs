use std::sync::Arc;

use herald_core::{Cursor, Kind, Polled, SecretRef};
use herald_kinds::{
    Call, Fault, Host, Job, Permit, Poll, Polling, SourceConfig, SourceKind, Unpolled, When,
};
use herald_ports::{Boxed, DynHttp, Erased, Http as _, Method};

use crate::feed::untitled;
use crate::{Feed, FeedOptions};

/// An RSS or Atom feed, as a kind of source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedKind {}

impl SourceKind for FeedKind {
    const NAME: &str = "feed";
    const DESCRIPTION: &str = "An RSS or Atom feed's entries.";
    const PERMITS: &[Permit] = &[Permit {
        feature: "read the feed's entries",
        platform_permission: &[],
        why: "herald reads the feed as anyone may, with no credential",
        documented: &[],
        when: When::Always,
        job: Job::Apart,
        calls: &[Call {
            method: Method::Get,
            path: "/*",
        }],
    }];
    const HOSTS: &[Host] = &[Host {
        origin: "{url}",
        when: When::Always,
    }];
    const CARRIES: &[&str] = &[
        "an `Accept` header naming Atom, RSS and XML, and herald's `User-Agent`",
        "`If-None-Match` and `If-Modified-Since` from the feed's last answer",
    ];

    type File = FeedOptions;
    type Options = FeedOptions;

    fn checked(file: FeedOptions) -> Result<FeedOptions, Fault> {
        file.check().map(|()| file).map_err(Fault::here)
    }
}

impl SourceConfig for FeedOptions {
    fn kind(&self) -> &'static str {
        FeedKind::NAME
    }

    fn token(&self) -> Option<&SecretRef> {
        None
    }

    fn kinds(&self) -> Vec<Kind> {
        vec![Kind::FEED_ENTRY]
    }

    fn backfill(&self) -> usize {
        self.backfill
    }

    fn projects(&self) -> Vec<String> {
        vec![untitled(&self.url)]
    }

    fn poller(&self, _: Option<herald_kinds::Credential>, _: bool) -> Polling {
        Polling::One(Arc::new(Entries(Feed::new(self))))
    }
}

/// A feed's entries.
#[derive(Debug)]
struct Entries(Feed);

impl Poll for Entries {
    fn api(&self) -> &str {
        self.0.api()
    }

    fn remembered(&self) -> usize {
        self.0.reading().remembered
    }

    fn polled<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        cursor: Option<&'a Cursor>,
        _: jiff::Timestamp,
    ) -> Boxed<'a, Result<Option<Polled>, Unpolled>> {
        Box::pin(async move {
            let answer = Erased(http)
                .send(self.0.request(cursor))
                .await
                .map_err(Unpolled::unreachable)?;
            if Feed::unchanged(&answer) {
                return Ok(None);
            }
            self.0
                .entries(&answer)
                .map(Some)
                .map_err(Unpolled::unreadable)
        })
    }
}

#[cfg(test)]
mod tests;
