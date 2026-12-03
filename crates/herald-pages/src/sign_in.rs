//! The status page's sign-in, rendered with no I/O: the paths it is served
//! at, its one cookie and what it holds, a signed-in viewer signed over
//! with the link key or a pending sign-in sealed under a key derived from
//! it, and the pages that sign a viewer in (ADR-0099 decision 6).

use std::collections::BTreeSet;
use std::fmt;
use std::fmt::Write as _;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use herald_core::{Happened, Happening};
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::html::escaped;

/// Where a viewer asks for a device code, under the server's base.
pub const DEVICE: &str = "/herald/status/device";

/// Where a viewer says they entered their code, under the server's base.
pub const DONE: &str = "/herald/status/device/done";

/// Where a viewer is sent to the forge's authorize page, under the
/// server's base.
pub const REDIRECT: &str = "/herald/status/redirect";

/// Where the forge sends a viewer back, under the server's base.
pub const SIGNED_IN: &str = "/herald/status/signed-in";

/// The cookie's name: `__Host-`, so it is set only over https, by the host
/// itself, for every path.
pub const COOKIE: &str = "__Host-herald-status";

/// What a signed-in viewer's cookie is signed for, before what it holds.
pub const VIEWED_PURPOSE: &str = "herald status page viewer ";

/// What a pending sign-in is sealed for.
pub const PENDING_PURPOSE: &str = "herald status page sign-in";

/// The most bytes a cookie's `Set-Cookie` value may hold, the least every
/// browser keeps (RFC 6265 §6.1).
pub const MOST_COOKIE: usize = 4096;

/// What the cookie's value begins with where it holds a signed-in viewer.
const VIEWED: &str = "v.";

/// What the cookie's value begins with where it holds a pending sign-in.
const PENDING: &str = "p.";

/// A signed-in viewer: the source they signed in through, the host its
/// forge names repositories on, when they are signed out, and the
/// repositories they administer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Viewed {
    /// The source they signed in through.
    pub source: String,
    /// The host its forge names repositories on.
    pub host: String,
    /// When they are signed out.
    pub until: Timestamp,
    /// The repositories they administer, among those the record named.
    pub repositories: BTreeSet<String>,
}

impl Viewed {
    /// What its cookie holds.
    #[must_use]
    pub fn held(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    /// The viewer `held` holds, where it holds one.
    #[must_use]
    pub fn read(held: &[u8]) -> Option<Self> {
        serde_json::from_slice(held).ok()
    }

    /// What a cookie holding `held` is signed over.
    #[must_use]
    pub fn signed(held: &[u8]) -> Vec<u8> {
        [VIEWED_PURPOSE.as_bytes(), held].concat()
    }

    /// Whether they are still signed in at `now`, where a viewer stays
    /// signed in for `lasts`: they are signed out after `now`, and no
    /// later than `lasts` from it.
    #[must_use]
    pub fn fresh(&self, now: Timestamp, lasts: SignedDuration) -> bool {
        self.until > now
            && now
                .checked_add(lasts)
                .is_ok_and(|latest| self.until <= latest)
    }

    /// Whether they administer the repository `repository` on `host`.
    #[must_use]
    pub fn administers(&self, host: &str, repository: &str) -> bool {
        self.host == host && self.repositories.contains(repository)
    }
}

/// The host and the repository `happened` names, where a signed-in viewer
/// may be shown it by them: a press's pull request, or the origin of an
/// event that came through one of `forged`, the sources that read that
/// forge themselves; an event's origin an app or a peer wrote names no
/// repository here.
#[must_use]
pub fn named<'h>(happened: &'h Happened, forged: &BTreeSet<String>) -> Option<(&'h str, &'h str)> {
    match &happened.did {
        Happening::Press {
            pull: Some(pull), ..
        } => Some((&pull.host, &pull.repository)),
        Happening::Event {
            source,
            origin: Some(origin),
            ..
        } if forged.contains(source) => Some((&origin.host, &origin.repository)),
        Happening::Press { .. } | Happening::Event { .. } => None,
    }
}

/// A sign-in begun and not yet finished, sealed in the cookie.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "flow", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Pending {
    /// A device code the viewer was shown.
    Device {
        /// The device code herald asks with.
        device_code: String,
        /// The code the viewer enters.
        user_code: String,
        /// The page they enter it at.
        verification: String,
        /// The token the Done form carries back.
        token: String,
        /// When it ends.
        until: Timestamp,
    },
    /// The forge's authorize page the viewer was sent to.
    Redirect {
        /// The state the forge sends back.
        state: String,
        /// The PKCE verifier.
        verifier: String,
        /// When it ends.
        until: Timestamp,
    },
}

impl Pending {
    /// When it ends.
    #[must_use]
    pub const fn until(&self) -> Timestamp {
        match self {
            Self::Device { until, .. } | Self::Redirect { until, .. } => *until,
        }
    }

    /// What is sealed.
    #[must_use]
    pub fn plain(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    /// The sign-in `plain` holds, where it holds one.
    #[must_use]
    pub fn read(plain: &[u8]) -> Option<Self> {
        serde_json::from_slice(plain).ok()
    }
}

impl fmt::Debug for Pending {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let flow = match self {
            Self::Device { .. } => "device",
            Self::Redirect { .. } => "redirect",
        };
        f.debug_struct("Pending")
            .field("flow", &flow)
            .field("until", &self.until())
            .finish_non_exhaustive()
    }
}

/// What the cookie holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Held {
    /// A signed-in viewer, as [`Viewed::held`] writes it, and its
    /// signature.
    Viewed {
        /// What it holds.
        held: Vec<u8>,
        /// Its signature over [`Viewed::signed`].
        signature: Vec<u8>,
    },
    /// A pending sign-in, sealed.
    Pending(Vec<u8>),
}

impl Held {
    /// The cookie's value.
    #[must_use]
    pub fn value(&self) -> String {
        match self {
            Self::Viewed { held, signature } => format!(
                "{VIEWED}{}.{}",
                URL_SAFE_NO_PAD.encode(held),
                URL_SAFE_NO_PAD.encode(signature)
            ),
            Self::Pending(sealed) => format!("{PENDING}{}", URL_SAFE_NO_PAD.encode(sealed)),
        }
    }

    /// What the cookie's value `value` holds, where it holds anything.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        if let Some(viewed) = value.strip_prefix(VIEWED) {
            let (held, signature) = viewed.split_once('.')?;
            return Some(Self::Viewed {
                held: URL_SAFE_NO_PAD.decode(held).ok()?,
                signature: URL_SAFE_NO_PAD.decode(signature).ok()?,
            });
        }
        let sealed = value.strip_prefix(PENDING)?;
        URL_SAFE_NO_PAD.decode(sealed).ok().map(Self::Pending)
    }

    /// The `Set-Cookie` value keeping it for `lasts`: sent back on a
    /// request from herald's own pages alone where `strict` says, else on
    /// the forge's redirect back too.
    #[must_use]
    pub fn cookie(&self, lasts: SignedDuration, strict: bool) -> String {
        cookie(&self.value(), lasts.as_secs().max(0), strict)
    }

    /// The `Set-Cookie` value [`Held::cookie`] gives, where it holds no
    /// more than [`MOST_COOKIE`] bytes.
    #[must_use]
    pub fn fitted(&self, lasts: SignedDuration, strict: bool) -> Option<String> {
        Some(self.cookie(lasts, strict)).filter(|cookie| cookie.len() <= MOST_COOKIE)
    }
}

/// The `Set-Cookie` value ending the cookie.
#[must_use]
pub fn ended() -> String {
    cookie("", 0, true)
}

/// The `Set-Cookie` value keeping `value` for `seconds`.
fn cookie(value: &str, seconds: i64, strict: bool) -> String {
    let same_site = if strict { "Strict" } else { "Lax" };
    format!("{COOKIE}={value}; Path=/; Max-Age={seconds}; HttpOnly; Secure; SameSite={same_site}")
}

/// The cookie's value among `headers`, where a `Cookie` header carries it.
#[must_use]
pub fn carried<'a>(headers: &[(&'a str, &'a str)]) -> Option<&'a str> {
    headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("cookie"))
        .flat_map(|(_, value)| value.split(';'))
        .find_map(|pair| {
            pair.trim()
                .split_once('=')
                .filter(|(name, _)| *name == COOKIE)
                .map(|(_, value)| value)
        })
}

/// What a page that signs a viewer in links: its stylesheet and the paths
/// it posts and sends to, each under the server's base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Linked<'a> {
    /// The server's base.
    pub base: &'a str,
}

impl Linked<'_> {
    /// `path` under the base, escaped.
    fn at(&self, path: &str) -> String {
        escaped(&format!("{}{path}", self.base))
    }

    /// A page titled `title` holding `body`.
    fn page(&self, title: &str, refresh: bool, body: &str) -> String {
        let mut out = String::from(
            "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
             <meta name=\"referrer\" content=\"no-referrer\">",
        );
        if refresh {
            let _ = write!(
                out,
                "<meta http-equiv=\"refresh\" content=\"0;url={}\">",
                self.at(crate::PAGE)
            );
        }
        let _ = writeln!(
            out,
            "<title>{title}</title><link rel=\"stylesheet\" href=\"{}\"></head>\n\
             <body><main><h1>herald status</h1>\n{body}</main></body></html>",
            self.at(crate::STYLESHEET)
        );
        out
    }

    /// The page offering the device flow and the redirect, each where it is
    /// offered.
    #[must_use]
    pub fn sign_in(&self, (device, redirect): (bool, bool)) -> String {
        let mut body = String::from(
            "<p>Sign in at the forge to see what herald did on the repositories you administer.</p>\n",
        );
        if device {
            let _ = writeln!(
                body,
                "<form method=\"post\" action=\"{}\"><button type=\"submit\">Sign in with a code</button></form>",
                self.at(DEVICE)
            );
        }
        if redirect {
            let _ = writeln!(
                body,
                "<p><a href=\"{}\">Sign in at the forge</a></p>",
                self.at(REDIRECT)
            );
        }
        self.page("herald status: sign in", false, &body)
    }

    /// The page showing the code `user_code` to enter at `verification`,
    /// and a Done form carrying `token`; saying the forge has not seen it
    /// entered yet where `waiting` says.
    #[must_use]
    pub fn device(
        &self,
        (user_code, verification): (&str, &str),
        token: &str,
        waiting: bool,
    ) -> String {
        let mut body = String::new();
        if waiting {
            body.push_str("<p>The forge has not seen the code entered yet.</p>\n");
        }
        let _ = writeln!(
            body,
            "<p>Enter <code>{}</code> at <a href=\"{}\">{}</a>, then press Done.</p>\n\
             <form method=\"post\" action=\"{}\"><input type=\"hidden\" name=\"token\" value=\"{}\">\
             <button type=\"submit\">Done</button></form>",
            escaped(user_code),
            escaped(verification),
            escaped(verification),
            self.at(DONE),
            escaped(token)
        );
        self.page("herald status: sign in", false, &body)
    }

    /// The page a signed-in viewer is answered with, which opens the status
    /// page.
    #[must_use]
    pub fn signed_in(&self) -> String {
        let body = format!(
            "<p>Signed in. <a href=\"{}\">Open the status page</a>.</p>\n",
            self.at(crate::PAGE)
        );
        self.page("herald status: signed in", true, &body)
    }
}
