//! The status page's sign-in, rendered with no I/O: the paths it is served
//! at, the names of its cookies, what a signed-in viewer's session holds,
//! and the pages that sign a viewer in (ADR-0099 decision 6).

use std::collections::BTreeSet;
use std::fmt::Write as _;

use herald_core::{Happened, Happening};

use crate::html::HTML;

/// Where a viewer asks for a device code, under the server's base.
pub const DEVICE: &str = "/status/device";

/// Where a viewer says they entered their code, under the server's base.
pub const DONE: &str = "/status/device/done";

/// Where a viewer is sent to the forge's authorize page, under the
/// server's base.
pub const REDIRECT: &str = "/status/redirect";

/// Where the forge sends a viewer back, under the server's base.
pub const SIGNED_IN: &str = "/status/signed-in";

/// The cookie a viewer's session is in: `__Host-`, as each of the sign-in's
/// is, so it is set only over https, by the host itself, for every path.
pub const COOKIE: &str = "__Host-herald-status";

/// The cookie a sign-in by the forge's redirect waits in.
pub const SIGN_IN_COOKIE: &str = "__Host-herald-status-sign-in";

/// The cookie a sign-in by a device code waits in.
pub const DEVICE_COOKIE: &str = "__Host-herald-status-device";

/// The field of the Done form that carries the code the viewer enters.
pub const CODE_FIELD: &str = "code";

/// The field of the Done form that carries the page they enter it at.
pub const AT_FIELD: &str = "at";

/// What a signed-in viewer is shown by: the host their forge names
/// repositories on, and the repositories they administer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Viewed {
    /// The host their forge names repositories on.
    pub host: String,
    /// The repositories they administer, among those the record named.
    pub repositories: BTreeSet<String>,
}

impl Viewed {
    /// What their session holds: the host, then each repository, one a
    /// line. A name that holds a line's end is left out, as it would read
    /// back as two.
    #[must_use]
    pub fn held(&self) -> String {
        std::iter::once(&self.host)
            .chain(&self.repositories)
            .filter(|named| !named.contains('\n'))
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The viewer `held` holds, where it holds one.
    #[must_use]
    pub fn read(held: &str) -> Option<Self> {
        let mut lines = held.split('\n');
        let host = lines.next().filter(|host| !host.is_empty())?;
        Some(Self {
            host: host.to_owned(),
            repositories: lines.map(str::to_owned).collect(),
        })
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
        HTML.escape(&format!("{}{path}", self.base)).into_owned()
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
    /// and a Done form carrying both; saying the forge has not seen it
    /// entered yet where `waiting` says.
    #[must_use]
    pub fn device(&self, (user_code, verification): (&str, &str), waiting: bool) -> String {
        let mut body = String::new();
        if waiting {
            body.push_str("<p>The forge has not seen the code entered yet.</p>\n");
        }
        let (code, at) = (HTML.escape(user_code), HTML.escape(verification));
        let _ = writeln!(
            body,
            "<p>Enter <code>{code}</code> at <a href=\"{at}\">{at}</a>, then press Done.</p>\n\
             <form method=\"post\" action=\"{}\">\
             <input type=\"hidden\" name=\"{CODE_FIELD}\" value=\"{code}\">\
             <input type=\"hidden\" name=\"{AT_FIELD}\" value=\"{at}\">\
             <button type=\"submit\">Done</button></form>",
            self.at(DONE)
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
