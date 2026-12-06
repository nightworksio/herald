//! `[status]`: the operator's status page, who may read it, and the tokens
//! that read its JSON (ADR-0099).

use std::collections::BTreeMap;
use std::net::IpAddr;

use herald_core::SourceName;
use herald_kinds::{ConfiguredStore, Source, Viewing};
use toml::Spanned;

use super::{Loader, Value};
use crate::config::{App, Server};
use crate::file::{AccessFile, FlowFile, ProxyFile, SignInFile, StatusFile};
use crate::status::{Status, StatusAccess, StatusProxy, StatusSignIn};

/// Why a page read by sign-in that names none is refused.
const UNNAMED: &str = "a page read by sign-in names the forge source viewers sign in through; add [status.sign_in] with its source and client_id";

/// Why a sign-in given where the page is not read by sign-in is refused.
const UNASKED: &str = "a sign-in is read only where access is \"sign-in\"; set access to \"sign-in\", or remove [status.sign_in]";

/// Whether `name` is a header's name: one or more of the characters a
/// token holds (RFC 9110 §5.6.2).
fn header_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
}

impl Loader<'_> {
    /// `[status]` as `value` gives it, its tokens none of `apps`' own and
    /// none of `store`'s.
    pub(super) fn status(
        &mut self,
        value: Option<Value<'_>>,
        (apps, sources): (&BTreeMap<String, App>, &BTreeMap<SourceName, Source>),
        server: &Server,
        store: Option<&ConfiguredStore>,
    ) -> Status {
        let value = value.map(|value| self.stood_in(value, super::unfilled::STATUS));
        let Some(file) = value.and_then(|value| self.typed::<StatusFile>(value, "status")) else {
            return Status::default();
        };
        let tokens = self.status_tokens(&file, apps, store);
        let most = file.most.map_or(Status::MOST, |most| {
            if most.get_ref().get() > Status::MOST_ALLOWED {
                self.error(
                    &most.span(),
                    "status.most",
                    format!(
                        "make it at most {}, the entries a day keeps where [store] activity.most is absent",
                        Status::MOST_ALLOWED
                    ),
                );
            }
            most.into_inner()
        });
        let serve = file.serve.as_ref().is_some_and(|serve| *serve.get_ref());
        let asked = file
            .access
            .as_ref()
            .map(|access| *access.get_ref())
            .unwrap_or_default();
        let span = file.access.as_ref().map(Spanned::span).unwrap_or_default();
        if let Some(proxy) = file.proxy.as_ref().filter(|_| asked != AccessFile::Proxy) {
            self.error(
                &proxy.header.span(),
                "status.proxy",
                "a proxy is read only where access is \"proxy\"; set access to \"proxy\", or remove [status.proxy]",
            );
        }
        if let Some(sign_in) = file
            .sign_in
            .as_ref()
            .filter(|_| asked != AccessFile::SignIn)
        {
            self.error(&sign_in.source.span(), "status.sign_in", UNASKED);
        }
        let access = match (asked, file.proxy, file.sign_in) {
            (AccessFile::Proxy, Some(proxy), _) => StatusAccess::Proxy(self.status_proxy(proxy)),
            (AccessFile::Proxy, None, _) => {
                self.error(
                    &span,
                    "status.access",
                    "a page read through a proxy names it; add [status.proxy] with its header and the addresses it sends from",
                );
                StatusAccess::Link
            }
            (AccessFile::SignIn, _, Some(sign_in)) => self.status_sign_in(sign_in, sources, server),
            (AccessFile::SignIn, _, None) => {
                self.error(&span, "status.access", UNNAMED);
                StatusAccess::Link
            }
            (AccessFile::Link, _, _) => StatusAccess::Link,
        };
        Status {
            serve,
            access,
            tokens,
            most,
        }
    }

    /// The sign-in `file` names, its source one of `sources` that signs a
    /// viewer in, and its redirect offered only with a client secret and
    /// `server`'s public address.
    fn status_sign_in(
        &mut self,
        file: SignInFile,
        sources: &BTreeMap<SourceName, Source>,
        server: &Server,
    ) -> StatusAccess {
        let name = SourceName::new(file.source.get_ref());
        let web = file.web.as_ref().map(|web| web.get_ref().as_str());
        let viewing = Viewing {
            client_id: file.client_id.get_ref(),
            web,
        };
        match sources.get(&name).map(|source| source.viewer(&viewing)) {
            None => self.error(
                &file.source.span(),
                "status.sign_in.source",
                format!(
                    "\"{}\" is no source of this config; name the GitHub or GitLab source viewers sign in through",
                    file.source.get_ref()
                ),
            ),
            Some(Err(why)) => self.error(&file.source.span(), "status.sign_in", why),
            Some(Ok(_)) => {}
        }
        if let Some(web) = &file.web
            && !web.get_ref().starts_with("https://")
        {
            self.error(
                &web.span(),
                "status.sign_in.web",
                "viewers sign in over https alone; give the forge's https:// web root",
            );
        }
        let flows = file
            .flows
            .as_ref()
            .map_or(&[FlowFile::Device][..], |flows| flows.get_ref());
        let flows_span = file.flows.as_ref().map(Spanned::span).unwrap_or_default();
        if flows.is_empty() {
            self.error(
                &flows_span,
                "status.sign_in.flows",
                "offer at least one way to sign in: \"device\", \"redirect\" or both",
            );
        }
        let redirect = flows.contains(&FlowFile::Redirect);
        if redirect && file.client_secret.is_none() {
            self.error(
                &flows_span,
                "status.sign_in.client_secret",
                "the redirect exchanges the forge's code with the client secret; name the secret holding it, or offer \"device\" alone",
            );
        }
        if redirect && server.url.is_none() {
            self.error(
                &flows_span,
                "status.sign_in.flows",
                "the redirect sends the viewer back to /herald/status/signed-in under [server] url; give [server] url, or offer \"device\" alone",
            );
        }
        if !redirect && file.client_secret.is_some() {
            self.error(
                &file.client_id.span(),
                "status.sign_in.client_secret",
                "the client secret is read only where flows offers \"redirect\"; offer it, or remove client_secret",
            );
        }
        let signed_in_for = file
            .signed_in_for
            .as_ref()
            .map_or(StatusSignIn::SIGNED_IN_FOR, |lasts| {
                let allowed = StatusSignIn::SIGNED_IN_LEAST..=StatusSignIn::SIGNED_IN_MOST;
                if !allowed.contains(&lasts.get_ref().0) {
                    self.error(
                        &lasts.span(),
                        "status.sign_in.signed_in_for",
                        format!(
                            "a viewer stays signed in from \"{}m\" to \"{}h\"; give signed_in_for within them",
                            StatusSignIn::SIGNED_IN_LEAST.as_mins(),
                            StatusSignIn::SIGNED_IN_MOST.as_hours()
                        ),
                    );
                }
                lasts.get_ref().0
            });
        StatusAccess::SignIn(StatusSignIn {
            source: name,
            client_id: file.client_id.into_inner(),
            client_secret: file.client_secret,
            web: file.web.map(Spanned::into_inner),
            device: flows.contains(&FlowFile::Device),
            redirect,
            signed_in_for,
        })
    }

    /// The SHA-256 of each token `file` names, in lowercase hex.
    fn status_tokens(
        &mut self,
        file: &StatusFile,
        apps: &BTreeMap<String, App>,
        store: Option<&ConfiguredStore>,
    ) -> Vec<String> {
        let served = store
            .and_then(|store| store.fronted())
            .map_or(&[][..], |fronted| fronted.tokens);
        let mut tokens: Vec<String> = Vec::new();
        for token in &file.tokens {
            let Some(hash) = herald_core::token_hash(token.get_ref()) else {
                self.error(
                    &token.span(),
                    "status.tokens",
                    "a token is written sha256: and its SHA-256 in 64 lowercase hex digits, as herald token status prints it",
                );
                continue;
            };
            if let Some((app, _)) = apps
                .iter()
                .find(|(_, app)| app.tokens.iter().any(|held| held == hash))
            {
                self.error(
                    &token.span(),
                    "status.tokens",
                    format!(
                        "apps.{app}.tokens lists this token too; give the status page a token of its own, as herald token status prints it"
                    ),
                );
            }
            if served.iter().any(|held| held.hex() == hash) {
                self.error(
                    &token.span(),
                    "status.tokens",
                    "store.tokens lists this token too; give the status page a token of its own, as herald token status prints it",
                );
            }
            if tokens.iter().any(|held| held == hash) {
                self.error(
                    &token.span(),
                    "status.tokens",
                    "this token is listed twice; list it once",
                );
            }
            tokens.push(hash.to_owned());
        }
        tokens
    }

    /// The proxy `file` names.
    fn status_proxy(&mut self, file: ProxyFile) -> StatusProxy {
        if !header_name(file.header.get_ref()) {
            self.error(
                &file.header.span(),
                "status.proxy.header",
                format!(
                    "\"{}\" is no header's name; write one such as \"X-Forwarded-User\"",
                    file.header.get_ref()
                ),
            );
        }
        if file.from.is_empty() {
            self.error(
                &file.header.span(),
                "status.proxy.from",
                "name each address the proxy sends from, such as from = [\"10.0.0.2\"]",
            );
        }
        let mut from = Vec::new();
        for address in &file.from {
            match address.get_ref().parse::<IpAddr>() {
                Ok(parsed) => from.push(parsed),
                Err(_) => self.error(
                    &address.span(),
                    "status.proxy.from",
                    format!(
                        "\"{}\" is no IP address; write one such as \"10.0.0.2\" or \"::1\"",
                        address.get_ref()
                    ),
                ),
            }
        }
        StatusProxy {
            header: file.header.into_inner(),
            from,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_s_name_is_a_token() {
        assert!(header_name("X-Forwarded-User"));
        assert!(header_name("x_auth~1"));
        for name in ["", "X Forwarded", "X:User", "Ü", "a\r\nb"] {
            assert!(!header_name(name), "{name:?}");
        }
    }
}
