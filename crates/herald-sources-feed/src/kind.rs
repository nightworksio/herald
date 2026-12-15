use std::sync::Arc;

use herald_core::{Cursor, Kind, Polled, SecretRef};
use herald_kinds::{
    Call, Fault, Host, Job, Permit, Poll, Polling, Probed, SourceConfig, SourceKind, Unpolled, When,
};
use herald_ports::{Boxed, DynHttp, Erased, Http as _, Method};

use crate::feed::untitled;
use crate::options::{CREDENTIAL_NOTE, FeedUrl};
use crate::{Feed, FeedOptions};

/// An RSS, Atom or JSON Feed feed, as a kind of source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedKind {}

impl SourceKind for FeedKind {
    const NAME: &str = "feed";
    const DESCRIPTION: &str = "An RSS, Atom or JSON Feed feed's entries.";
    const PERMITS: &[Permit] = &[Permit {
        feature: "read the feed's entries",
        platform_permission: &[],
        why: "herald reads the feed as anyone may, or with the credential its URL carries where a secret holds the URL",
        documented: &[],
        when: When::Always,
        job: Job::Apart,
        calls: &[Call {
            method: Method::Get,
            path: "/*",
        }],
    }];
    const HOSTS: &[Host] = &[Host {
        origin: "{url=the URL the secret {url.secret} holds}",
        when: When::Always,
    }];
    const CARRIES: &[&str] = &[
        "an `Accept` header naming Atom, RSS, JSON Feed, XML and JSON, and herald's `User-Agent`",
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
        self.url.secret()
    }

    fn kinds(&self) -> Vec<Kind> {
        vec![Kind::FEED_ENTRY]
    }

    fn backfill(&self) -> usize {
        self.backfill
    }

    fn projects(&self) -> Vec<String> {
        match &self.url {
            FeedUrl::Plain(url) => vec![untitled(url)],
            FeedUrl::Secret(_) => Vec::new(),
        }
    }

    fn notes(&self) -> Vec<&'static str> {
        if self.url.carries_credential() {
            vec![CREDENTIAL_NOTE]
        } else {
            Vec::new()
        }
    }

    fn poller(&self, url: Option<herald_kinds::Credential>, _: bool) -> Polling {
        let secret = url.and_then(herald_kinds::Credential::named);
        Polling::One(Arc::new(Entries::new(Feed::of(self, secret))))
    }
}

/// A feed's entries, asked at the base its feed names.
#[derive(Debug)]
struct Entries(Feed, String);

impl Entries {
    fn new(feed: Feed) -> Self {
        let api = feed.api();
        Self(feed, api)
    }
}

impl Poll for Entries {
    fn api(&self) -> &str {
        &self.1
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
            let request = self.0.request(cursor).map_err(Unpolled::unread)?;
            let answer = Erased(http)
                .send(request)
                .await
                .map_err(Unpolled::unreachable)?;
            if Feed::unchanged(&answer) {
                return Ok(None);
            }
            self.0
                .entries_since(&answer, cursor)
                .map(Some)
                .map_err(Unpolled::unread)
        })
    }

    fn probed<'a>(&'a self, _http: &'a dyn DynHttp) -> Boxed<'a, Vec<Probed>> {
        let notes = self
            .0
            .path_note()
            .map(|why| Probed::note("guard_path", why))
            .into_iter()
            .collect();
        Box::pin(std::future::ready(notes))
    }
}

#[cfg(test)]
mod tests;
