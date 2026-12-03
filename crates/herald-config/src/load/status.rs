//! `[status]`: the operator's status page, who may read it, and the tokens
//! that read its JSON (ADR-0099).

use std::collections::BTreeMap;
use std::net::IpAddr;

use toml::Spanned;

use super::{Loader, Value};
use crate::config::App;
use crate::file::{AccessFile, AppFile, ProxyFile, StatusFile};
use crate::status::{Status, StatusAccess, StatusProxy};

/// Why a page served with an access herald does not serve is refused.
const UNSERVED: &str = "herald serves the status page with access = \"proxy\" alone; set access to \"proxy\" and name the proxy in [status.proxy], or set serve to false";

/// Whether `name` is a header's name: one or more of the characters a
/// token holds (RFC 9110 §5.6.2).
fn header_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
}

impl Loader<'_> {
    /// `[status]` as `value` gives it, its tokens none of `apps`' own.
    pub(super) fn status(
        &mut self,
        value: Option<Value<'_>>,
        apps: &BTreeMap<String, App>,
    ) -> Status {
        let Some(file) = value.and_then(|value| self.typed::<StatusFile>(value, "status")) else {
            return Status::default();
        };
        let tokens = self.status_tokens(&file, apps);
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
        let access = match (asked, file.proxy) {
            (AccessFile::Proxy, Some(proxy)) => StatusAccess::Proxy(self.status_proxy(proxy)),
            (AccessFile::Proxy, None) => {
                let span = file.access.as_ref().map(Spanned::span).unwrap_or_default();
                self.error(
                    &span,
                    "status.access",
                    "a page read through a proxy names it; add [status.proxy] with its header and the addresses it sends from",
                );
                StatusAccess::Link
            }
            (unproxied, Some(proxy)) => {
                self.error(
                    &proxy.header.span(),
                    "status.proxy",
                    "a proxy is read only where access is \"proxy\"; set access to \"proxy\", or remove [status.proxy]",
                );
                Self::unproxied(unproxied)
            }
            (unproxied, None) => Self::unproxied(unproxied),
        };
        if serve && asked != AccessFile::Proxy {
            let span = file
                .access
                .as_ref()
                .map(Spanned::span)
                .or_else(|| file.serve.as_ref().map(Spanned::span))
                .unwrap_or_default();
            self.error(&span, "status.access", UNSERVED);
        }
        Status {
            serve,
            access,
            tokens,
            most,
        }
    }

    fn unproxied(access: AccessFile) -> StatusAccess {
        match access {
            AccessFile::SignIn => StatusAccess::SignIn,
            AccessFile::Link | AccessFile::Proxy => StatusAccess::Link,
        }
    }

    /// The SHA-256 of each token `file` names, in lowercase hex.
    fn status_tokens(&mut self, file: &StatusFile, apps: &BTreeMap<String, App>) -> Vec<String> {
        let mut tokens: Vec<String> = Vec::new();
        for token in &file.tokens {
            let Some(hash) = AppFile::hash(token.get_ref()) else {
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

    #[test]
    fn link_and_proxy_read_as_a_link_and_sign_in_as_itself() {
        assert_eq!(Loader::unproxied(AccessFile::Link), StatusAccess::Link);
        assert_eq!(Loader::unproxied(AccessFile::Proxy), StatusAccess::Link);
        assert_eq!(Loader::unproxied(AccessFile::SignIn), StatusAccess::SignIn);
    }
}
