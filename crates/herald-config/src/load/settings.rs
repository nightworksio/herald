//! `[http]`, `[server]`, `[render]`, `[announce]` and `[run]`: the bounds, waits and
//! limits herald keeps.

use std::num::NonZeroUsize;
use std::ops::Range;

use herald_core::{Duration, Inbound, RecordKind, Sandbox, Size};
use herald_kinds::ConfiguredStore;
use herald_ports::Outbound;
use jiff::SignedDuration;
use lunarlight_egress::{Proxy, Roots};
use lunarlight_redact::Learned;
use lunarlight_secret::SecretText;
use toml::Spanned;

use super::{Loader, Value};
use crate::config::{Announce, Cli, Doctor, HeldSessions, KeyCache, Log, Root, Run, Server, Work};
use crate::file::{
    AnnounceFile, CliFile, DoctorFile, HttpFile, InboundFile, KeyCacheFile, LogFile, PageFile,
    RedirectFile, RenderFile, RootFile, RootName, RunFile, ServerFile, SessionsFile, WorkFile,
};

impl Loader<'_> {
    /// `[http]` as `file` gives it, its CA file read through `read`.
    pub(super) fn http(
        &mut self,
        file: HttpFile,
        read: &dyn Fn(&str) -> Result<String, String>,
    ) -> Outbound {
        let defaults = Outbound::default();
        let total = file.total.map_or(defaults.total, |total| total.0);
        let connect = file.connect.map_or(defaults.connect, |connect| {
            if connect.get_ref().0 > total {
                self.error(
                    &connect.span(),
                    "http.connect",
                    "a connection may take no longer than the whole request; make connect at most total",
                );
            }
            connect.into_inner().0
        });
        let proxy = file.proxy.map_or(Proxy::Environment, |proxy| {
            match proxy.get_ref().as_str() {
                "environment" => Proxy::Environment,
                "none" => Proxy::Direct,
                url if url.starts_with("http://") || url.starts_with("https://") => {
                    Proxy::At(SecretText::plain(url))
                }
                other => {
                    self.error(
                        &proxy.span(),
                        "http.proxy",
                        format!(
                            "\"{other}\" is no proxy; write \"environment\", \"none\" or a proxy's http or https URL"
                        ),
                    );
                    Proxy::Direct
                }
            }
        });
        let roots = file
            .ca_file
            .and_then(|ca_file| match read(ca_file.get_ref()) {
                Ok(pem) if pem.contains("-----BEGIN CERTIFICATE-----") => Some(Roots {
                    origin: ca_file.get_ref().clone(),
                    pem,
                }),
                Ok(_) => {
                    self.error(
                        &ca_file.span(),
                        "http.ca_file",
                        format!("{} holds no PEM certificate", ca_file.get_ref()),
                    );
                    None
                }
                Err(error) => {
                    self.error(
                        &ca_file.span(),
                        "http.ca_file",
                        format!("{} could not be read: {error}", ca_file.get_ref()),
                    );
                    None
                }
            });
        let body = self.most(
            file.body.map(|body| (body.span(), body.into_inner().0)),
            defaults.body,
            Outbound::BODY_MOST,
            "http.body",
            &Size::written(Outbound::BODY_MOST),
        );
        let retry = Outbound::retry(
            self.most(
                file.retries.map(|times| (times.span(), times.into_inner())),
                Outbound::RETRIES,
                Outbound::RETRIES_MOST,
                "http.retries",
                &Outbound::RETRIES_MOST.to_string(),
            ),
            self.most(
                file.retry_wait
                    .map(|wait| (wait.span(), wait.into_inner().0)),
                Outbound::RETRY_WAIT,
                Outbound::RETRY_WAIT_MOST,
                "http.retry_wait",
                &format!("\"{}\"", Duration(Outbound::RETRY_WAIT_MOST).written()),
            ),
            self.most(
                file.retry_after
                    .map(|after| (after.span(), after.into_inner().0)),
                Outbound::RETRY_AFTER,
                Outbound::RETRY_AFTER_MOST,
                "http.retry_after",
                &format!("\"{}\"", Duration(Outbound::RETRY_AFTER_MOST).written()),
            ),
        );
        Outbound {
            connect,
            total,
            proxy,
            roots,
            body,
            retry,
        }
    }

    /// `[server]` as `file` gives it, over the store `store`.
    /// herald's public address, as `[server] url` gives it, where it is a
    /// web address.
    fn server_url(&mut self, url: toml::Spanned<String>) -> Option<String> {
        if herald_core::web_url(url.get_ref()) {
            return Some(url.into_inner());
        }
        self.error(
            &url.span(),
            "server.url",
            format!(
                "{} is not a web address; give herald's public address, such as \"https://herald.example\"",
                herald_core::quoted_url(url.get_ref())
            ),
        );
        None
    }

    /// What `/` answers, as `[server] root` gives it: a redirect only to
    /// an HTTPS address, or a plain HTTP one on a loopback host, naming no
    /// user.
    fn root(&mut self, root: Option<Spanned<RootFile>>) -> Root {
        let Some(root) = root else {
            return Root::default();
        };
        let span = root.span();
        match root.into_inner() {
            RootFile::Named(RootName::Page) => Root::default(),
            RootFile::Named(RootName::None) => Root::Nothing,
            RootFile::Page(PageFile { entries }) => {
                if entries > Root::ENTRIES_MOST {
                    self.error(
                        &span,
                        "server.root.entries",
                        format!(
                            "the page tells at most {} entries, a feed's longest page; make entries at most that",
                            Root::ENTRIES_MOST
                        ),
                    );
                }
                Root::Page { entries }
            }
            RootFile::Redirect(RedirectFile { redirect }) => {
                let address = herald_core::Address::parse(&redirect).filter(|address| {
                    herald_core::web_url(&redirect)
                        && !address.names_a_user()
                        && (address.scheme() == "https" || herald_ports::loopback(address.host()))
                });
                if let Some(address) = address {
                    return Root::Redirect(address.written().to_owned());
                }
                self.error(
                    &span,
                    "server.root",
                    format!(
                        "{} is no address to send / to; write an https:// address naming no user, or plain http:// on a loopback host",
                        herald_core::quoted_url(&redirect)
                    ),
                );
                Root::default()
            }
        }
    }

    pub(super) fn server(&mut self, file: ServerFile, store: Option<&ConfiguredStore>) -> Server {
        let defaults = Server::default();
        let listen = file.listen.map_or(defaults.listen, |listen| {
            if listen.get_ref().parse::<std::net::SocketAddr>().is_err() {
                self.error(
                    &listen.span(),
                    "server.listen",
                    format!(
                        "\"{}\" is not an address and a port; write one such as \"{}\"",
                        listen.get_ref(),
                        Server::LISTEN
                    ),
                );
            }
            listen.into_inner()
        });
        let base = file.base.map_or_else(String::new, |base| {
            if !base
                .get_ref()
                .strip_prefix('/')
                .is_some_and(|rest| herald_core::path_of_names(rest, 1..=usize::MAX))
            {
                self.error(
                    &base.span(),
                    "server.base",
                    format!(
                        "\"{}\" is not a path to serve under; write one such as \"/herald\", starting with / and ending without one",
                        base.get_ref()
                    ),
                );
            }
            base.into_inner()
        });
        let keys = file.keys.cache.map_or(KeyCache::Memory, |cache| {
            if *cache.get_ref() == KeyCacheFile::Memory {
                return KeyCache::Memory;
            }
            if let Some(store) = store
                && !store.keeps(RecordKind::Keys)
            {
                let hint = store
                    .kept_by(RecordKind::Keys)
                    .unwrap_or_else(|| "give a store that keeps records".to_owned());
                self.error(
                    &cache.span(),
                    "server.keys.cache",
                    format!(
                        "the {} store keeps no keys; keep them in \"memory\", or {hint}",
                        store.kind()
                    ),
                );
            }
            KeyCache::Store
        });
        let count = |given: Option<NonZeroUsize>, default| given.map_or(default, NonZeroUsize::get);
        let url = file.url.and_then(|url| self.server_url(url));
        let root = self.root(file.root);
        Server {
            listen,
            base,
            url,
            root,
            jobs: count(file.jobs, defaults.jobs),
            queue: count(file.queue, count(file.jobs, defaults.jobs)),
            connections: count(file.connections, defaults.connections),
            body: self.most(
                file.body.map(|body| (body.span(), body.into_inner().0)),
                defaults.body,
                Server::BODY_MOST,
                "server.body",
                &Size::written(Server::BODY_MOST),
            ),
            fetches: file.fetches.unwrap_or(defaults.fetches),
            completions: count(file.completions, defaults.completions),
            silence: file.silence.map_or(defaults.silence, |silence| silence.0),
            keys,
            keys_refreshed: file
                .keys
                .refresh_after
                .map_or(defaults.keys_refreshed, |after| after.0),
            keys_reread: file
                .keys
                .reread_after
                .map_or(defaults.keys_reread, |after| after.0),
            keys_most: count(file.keys.most, defaults.keys_most),
            inbound: self.inbound(file.inbound, file.keys.document),
            busy_retry: file.busy_retry.map_or(Server::BUSY_RETRY, |after| after.0),
            read: file.read.map_or(Server::READ, |read| read.0),
            held: self.held(file.held, file.read),
            accept_pause: file
                .accept_pause
                .map_or(Server::ACCEPT_PAUSE, |pause| pause.0),
            sessions: self.sessions(file.sessions),
            work: self.work(file.work),
        }
    }

    fn work(&mut self, file: WorkFile) -> Work {
        let spare = file.spare.map_or(Work::SPARE, |spare| spare.0);
        let spare_requests = file.spare_requests.unwrap_or(Work::SPARE_REQUESTS);
        if let Some(after) = &file.after
            && after.get_ref().0 <= spare
        {
            self.error(
                &after.span(),
                "server.work.after",
                "no send would start after the answer; make after longer than spare",
            );
        }
        if let Some(requests) = &file.requests
            && requests.get_ref().get() <= spare_requests
        {
            self.error(
                &requests.span(),
                "server.work.requests",
                "no send would start; make requests more than spare_requests",
            );
        }
        Work {
            after: file.after.map(|after| after.into_inner().0),
            spare,
            requests: file.requests.map(Spanned::into_inner),
            spare_requests,
        }
    }

    /// `given`, where it is no more than `most`; a value past it is named
    /// as a mistake by `path`, with `most` written as `shown`.
    fn most<T: PartialOrd + Copy>(
        &mut self,
        given: Option<(Range<usize>, T)>,
        default: T,
        most: T,
        path: &str,
        shown: &str,
    ) -> T {
        let Some((span, given)) = given else {
            return default;
        };
        if given > most {
            self.error(
                &span,
                path,
                format!(
                    "make it at most {shown}, four times its default; a wider bound loosens what herald holds a request or a template to"
                ),
            );
        }
        given
    }

    fn inbound(&mut self, file: InboundFile, document: Option<Spanned<Size>>) -> Inbound {
        let defaults = Inbound::DEFAULT;
        let most = Inbound::MOST;
        let covered = file
            .covered
            .map(|covered| (covered.span(), covered.into_inner().get()));
        if let Some((span, given)) = &covered
            && *given < Inbound::LEAST_COVERED
        {
            self.error(
                span,
                "server.inbound.covered",
                format!(
                    "an ActivityPub signature covers at least {} headers; make it at least that",
                    Inbound::LEAST_COVERED
                ),
            );
        }
        let covered = self.most(
            covered,
            defaults.covered,
            most.covered,
            "server.inbound.covered",
            &most.covered.to_string(),
        );
        Inbound {
            replay_window: self.most(
                file.replay_window
                    .map(|window| (window.span(), window.into_inner().0)),
                defaults.replay_window,
                most.replay_window,
                "server.inbound.replay_window",
                &format!("\"{}m\"", most.replay_window.as_mins()),
            ),
            signatures: self.most(
                file.signatures
                    .map(|signatures| (signatures.span(), signatures.into_inner().get())),
                defaults.signatures,
                most.signatures,
                "server.inbound.signatures",
                &most.signatures.to_string(),
            ),
            covered,
            document: self.document(document),
        }
    }

    /// `[server.keys] document`, which may only lower the bound ADR-0007
    /// holds a key's document to.
    fn document(&mut self, document: Option<Spanned<Size>>) -> usize {
        let most = Inbound::MOST.document;
        let Some(document) = document else {
            return Inbound::DEFAULT.document;
        };
        let given = document.get_ref().0;
        if given > most {
            self.error(
                &document.span(),
                "server.keys.document",
                format!(
                    "make it at most {}; a key's document is read no further than that, and a setting may only lower it",
                    Size::written(most)
                ),
            );
        }
        given
    }

    /// `[server] held`, where a connection is held at least as long as it
    /// may take to send its headers.
    fn held(&mut self, held: Option<Spanned<Duration>>, read: Option<Duration>) -> SignedDuration {
        let read = read.map_or(Server::READ, |read| read.0);
        let Some(held) = held else {
            return Server::HELD.max(read);
        };
        if held.get_ref().0 < read {
            self.error(
                &held.span(),
                "server.held",
                "a connection is held at least as long as it may take to send its headers; make held at least read",
            );
        }
        held.into_inner().0
    }

    fn sessions(&mut self, file: SessionsFile) -> HeldSessions {
        let first_wait = file
            .first_wait
            .map_or(HeldSessions::FIRST_WAIT, |first| first.0);
        let longest_wait = file.longest_wait.map_or_else(
            || HeldSessions::LONGEST_WAIT.max(first_wait),
            |longest| {
                if longest.get_ref().0 < first_wait {
                    self.error(
                        &longest.span(),
                        "server.sessions.longest_wait",
                        "the longest wait is at least the first; make longest_wait at least first_wait",
                    );
                }
                longest.into_inner().0
            },
        );
        HeldSessions {
            first_wait,
            longest_wait,
            jitter: file.jitter.unwrap_or(true),
            stale: file.stale.map_or(HeldSessions::STALE, |stale| stale.0),
        }
    }

    fn announce(&mut self, value: Option<Value<'_>>) -> Announce {
        value
            .and_then(|value| self.typed::<AnnounceFile>(value, "announce"))
            .map_or_else(Announce::default, |file| Announce {
                lease: file.lease.map_or(Announce::LEASE, |lease| lease.0),
                latest_attempts: file
                    .latest_attempts
                    .map_or(Announce::LATEST_ATTEMPTS, NonZeroUsize::get),
            })
    }

    pub(super) fn doctor(&mut self, value: Option<Value<'_>>) -> Doctor {
        value
            .and_then(|value| self.typed::<DoctorFile>(value, "doctor"))
            .map_or_else(Doctor::default, |file| Doctor {
                private_to_public: file.private_to_public.unwrap_or_default(),
                private_kinds: file.private_kinds.unwrap_or_default(),
            })
    }

    pub(super) fn cli(&mut self, value: Option<Value<'_>>) -> Cli {
        value
            .and_then(|value| self.typed::<CliFile>(value, "cli"))
            .map_or_else(Cli::default, |file| Cli {
                private: file.private.unwrap_or_default(),
            })
    }

    pub(super) fn log(&mut self, value: Option<Value<'_>>) -> Log {
        value
            .and_then(|value| self.typed::<LogFile>(value, "log"))
            .map_or_else(Log::default, |file| Log {
                level: file.level.unwrap_or_default(),
                format: file.format.unwrap_or_default(),
                scrub_from: file.scrub_from.unwrap_or(Log::SCRUB_FROM),
                scrub_warn_past: file.scrub_warn_past.unwrap_or(Learned::MANY_VALUES),
            })
    }

    /// `[announce]`, and `[run]`, whose deadline must be longer than
    /// `[server.work]`'s `spare`.
    pub(super) fn announcing(
        &mut self,
        (announce, run): (Option<Value<'_>>, Option<Value<'_>>),
        spare: SignedDuration,
    ) -> (Announce, Run) {
        (self.announce(announce), self.run(run, spare))
    }

    fn run(&mut self, value: Option<Value<'_>>, spare: SignedDuration) -> Run {
        value
            .and_then(|value| self.typed::<RunFile>(value, "run"))
            .map_or_else(Run::default, |file| Run {
                routes: file.routes.unwrap_or(Run::ROUTES),
                sources: file.sources.unwrap_or(Run::SOURCES),
                failing_polls: self.most(
                    file.failing_polls
                        .map(|polls| (polls.span(), polls.into_inner())),
                    Run::FAILING_POLLS,
                    Run::FAILING_POLLS_MOST,
                    "run.failing_polls",
                    &Run::FAILING_POLLS_MOST.to_string(),
                ),
                deadline: file
                    .deadline
                    .map_or(Run::DEADLINE, |deadline| self.deadline(&deadline, spare)),
            })
    }

    fn deadline(&mut self, deadline: &Spanned<Duration>, spare: SignedDuration) -> SignedDuration {
        if deadline.get_ref().0 <= spare {
            self.error(
                &deadline.span(),
                "run.deadline",
                "no source would start; make deadline longer than [server.work] spare",
            );
        }
        deadline.get_ref().0
    }

    pub(super) fn render(&mut self, value: Option<Value<'_>>) -> Sandbox {
        value
            .and_then(|value| self.typed::<RenderFile>(value, "render"))
            .map_or(Sandbox::DEFAULT, |file| self.sandbox(file))
    }

    fn sandbox(&mut self, file: RenderFile) -> Sandbox {
        let defaults = Sandbox::DEFAULT;
        let most = Sandbox::MOST;
        Sandbox {
            fuel: self.most(
                file.fuel.map(|fuel| (fuel.span(), fuel.into_inner().get())),
                defaults.fuel,
                most.fuel,
                "render.fuel",
                &most.fuel.to_string(),
            ),
            recursion: self.most(
                file.recursion
                    .map(|recursion| (recursion.span(), recursion.into_inner().get())),
                defaults.recursion,
                most.recursion,
                "render.recursion",
                &most.recursion.to_string(),
            ),
            output: self.most(
                file.output
                    .map(|output| (output.span(), output.into_inner().0)),
                defaults.output,
                most.output,
                "render.output",
                &Size::written(most.output),
            ),
        }
    }
}
