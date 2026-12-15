use herald_core::{Facts, Sent, Waits};
use lunarlight_crypto::encode_base64;
use lunarlight_secret::{Secret, SecretText};

use crate::message::{Position, Written};

/// The most bytes one reply of a server may hold.
pub const REPLY_MOST: usize = 16_384;

/// The most bytes one line of a reply may hold, its line end aside.
pub const LINE_MOST: usize = 2_048;

/// The most lines one reply may hold.
pub const REPLY_LINES: usize = 128;

/// Why a server that sent more after its answer to STARTTLS, before TLS
/// began, is sent nothing: someone between may have added it (RFC 3207
/// §6).
pub const INJECTED: &str = "the SMTP server sent more after its answer to STARTTLS, before TLS began, which someone between may have added, so herald sends nothing";

/// An SMTP server, as a refusal names it.
pub const SMTP: &str = "the SMTP server";

/// Why a server that does not offer STARTTLS is not sent to (RFC 3207 §6).
pub const STRIPPED: &str = "the SMTP server does not offer STARTTLS, which tls = \"starttls\" requires, so herald sends nothing; someone between may have removed it, or the server takes TLS on another port";

/// One reply of a server: its code, its enhanced status code where its
/// first line gives one, and its lines' text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// The three-digit code.
    pub code: u16,
    /// The enhanced status code, such as `5.7.8` (RFC 3463), where given.
    pub enhanced: Option<String>,
    /// The text of each line, after its code.
    pub lines: Vec<String>,
}

impl Reply {
    /// The reply as a refusal names it: its codes alone, never its text.
    #[must_use]
    pub fn named(&self) -> String {
        self.enhanced.as_ref().map_or_else(
            || self.code.to_string(),
            |enhanced| format!("{} {enhanced}", self.code),
        )
    }

    const fn class(&self) -> u16 {
        self.code / 100
    }
}

/// Why the bytes a server sent are no reply herald reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Garbled {
    /// A line holds no three-digit code, or one other than the line before.
    Unreadable,
    /// A line, or the whole reply, is longer than herald reads.
    Longer,
}

impl Garbled {
    /// Why, as a refusal says it.
    #[must_use]
    pub const fn why(self) -> &'static str {
        match self {
            Self::Unreadable => "the SMTP server answered with something that is no SMTP reply",
            Self::Longer => "the SMTP server answered with a reply longer than herald reads",
        }
    }
}

/// The bytes a server sent, read into replies as they complete, each
/// reply at most [`REPLY_MOST`] bytes, every line's code, separator and
/// line end counted, in at most [`REPLY_LINES`] lines.
#[derive(Debug, Default)]
pub struct Replies {
    buffered: Vec<u8>,
    lines: Vec<String>,
    bytes: usize,
    code: Option<u16>,
}

impl Replies {
    /// Takes `bytes`, the next the server sent.
    pub fn take(&mut self, bytes: &[u8]) {
        self.buffered.extend_from_slice(bytes);
    }

    /// Whether it holds bytes of no whole reply yet: what the server sent
    /// beyond the replies read.
    #[must_use]
    pub fn pending(&self) -> bool {
        !self.buffered.is_empty() || !self.lines.is_empty()
    }

    /// The next whole reply, where the bytes taken complete one.
    ///
    /// # Errors
    ///
    /// Where they are no reply herald reads.
    pub fn reply(&mut self) -> Result<Option<Reply>, Garbled> {
        while let Some(end) = self.buffered.windows(2).position(|pair| pair == b"\r\n") {
            let line: Vec<u8> = self.buffered.drain(..end + 2).take(end).collect();
            if line.len() > LINE_MOST {
                return Err(Garbled::Longer);
            }
            let line = String::from_utf8_lossy(&line).into_owned();
            let (code, last, text) = parsed(&line).ok_or(Garbled::Unreadable)?;
            if self.code.is_some_and(|before| before != code) {
                return Err(Garbled::Unreadable);
            }
            self.code = Some(code);
            self.bytes += line.len() + 2;
            self.lines.push(text.to_owned());
            if self.bytes > REPLY_MOST || self.lines.len() > REPLY_LINES {
                return Err(Garbled::Longer);
            }
            if last {
                self.code = None;
                self.bytes = 0;
                let lines = std::mem::take(&mut self.lines);
                let enhanced = lines.first().and_then(|first| enhanced(first));
                return Ok(Some(Reply {
                    code,
                    enhanced,
                    lines,
                }));
            }
        }
        if self.buffered.len() > LINE_MOST {
            return Err(Garbled::Longer);
        }
        Ok(None)
    }
}

/// A line's code, whether it ends its reply, and its text.
fn parsed(line: &str) -> Option<(u16, bool, &str)> {
    let digits = line.get(..3)?;
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let code: u16 = digits
        .parse()
        .ok()
        .filter(|code| (200..600).contains(code))?;
    let text = line.get(4..).unwrap_or_default();
    match line.as_bytes().get(3) {
        None | Some(b' ') => Some((code, true, text)),
        Some(b'-') => Some((code, false, text)),
        Some(_) => None,
    }
}

/// The enhanced status code `text` starts with, where it starts with one:
/// a class of 2, 4 or 5, a subject and a detail of at most three digits
/// each (RFC 3463 §2).
fn enhanced(text: &str) -> Option<String> {
    let code = text.split(' ').next()?;
    let mut parts = code.split('.');
    let class = parts.next()?;
    let rest: Vec<&str> = parts.collect();
    let digits = |part: &&str| {
        (1..=3).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    (["2", "4", "5"].contains(&class) && rest.len() == 2 && rest.iter().all(digits))
        .then(|| code.to_owned())
}

/// How a session signs in, once the connection is secured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Auth {
    /// `AUTH PLAIN` with a user name and a password (RFC 4616).
    Plain {
        /// The user name.
        username: String,
        /// The password.
        password: Secret<String>,
    },
    /// `AUTH LOGIN` with a user name and a password.
    Login {
        /// The user name.
        username: String,
        /// The password.
        password: Secret<String>,
    },
    /// `AUTH XOAUTH2` with a user name and an access token.
    Xoauth2 {
        /// The user name.
        username: String,
        /// The token.
        token: Secret<String>,
    },
}

impl Auth {
    /// The mechanism, as `AUTH` and `EHLO` name it.
    #[must_use]
    pub const fn mechanism(&self) -> &'static str {
        match self {
            Self::Plain { .. } => "PLAIN",
            Self::Login { .. } => "LOGIN",
            Self::Xoauth2 { .. } => "XOAUTH2",
        }
    }

    /// The `AUTH` line it starts with, its credential in an initial
    /// response where it sends one there (RFC 4954 §4).
    fn first(&self) -> SecretText {
        match self {
            Self::Plain { username, password } => {
                let mut value = vec![0];
                value.extend_from_slice(username.as_bytes());
                value.push(0);
                value.extend_from_slice(password.expose().as_bytes());
                SecretText::plain("AUTH PLAIN ")
                    .and_secret(encoded(password, &value))
                    .and("\r\n")
            }
            Self::Login { .. } => SecretText::plain("AUTH LOGIN\r\n"),
            Self::Xoauth2 { username, token } => {
                let value = format!("user={username}\x01auth=Bearer {}\x01\x01", token.expose());
                SecretText::plain("AUTH XOAUTH2 ")
                    .and_secret(encoded(token, value.as_bytes()))
                    .and("\r\n")
            }
        }
    }
}

/// A secret holding `value` in base64, named as `named`.
fn encoded(named: &Secret<String>, value: &[u8]) -> Secret<String> {
    Secret::named_if(named.name(), encode_base64(value))
}

/// What a session does next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// Writes this line, and reads the reply.
    Say(SecretText),
    /// Writes the message, ending in the line `.`, and reads the reply.
    Data(String),
    /// Upgrades the connection to TLS in place; nothing is read.
    Upgrade,
    /// Says `QUIT`, reads its reply whatever it is, and ends with this.
    Quit(Sent),
}

/// What a session is for: a message to send, or a probe that signs in
/// and sends nothing.
#[derive(Debug, Clone, Copy)]
pub enum Errand<'a> {
    /// Sends this message, naming each recipient by its place.
    Send(&'a Written, &'a [Position]),
    /// Signs in, and ends before `MAIL FROM`.
    Probe,
}

/// A message a session sends, and each recipient's place.
#[derive(Debug, Clone, Copy)]
struct Message<'a> {
    written: &'a Written,
    places: &'a [Position],
}

/// Where a session is.
#[derive(Debug, Clone, Copy)]
enum At<'a> {
    Greeting,
    Hello,
    StartingTls,
    Authenticating,
    LoggingIn,
    Proving,
    Mail(Message<'a>),
    Recipient(Message<'a>, usize),
    Data(Message<'a>),
    Sent,
}

/// One SMTP session, written without input or output (RFC 5321): handed
/// each reply, it says what to do next. It upgrades to TLS where told and
/// refuses a server that does not offer it, says `EHLO` again after TLS,
/// and names each failure by its stage and codes alone.
#[derive(Debug)]
pub struct Session<'a> {
    hello: &'a str,
    starttls: bool,
    auth: &'a Auth,
    errand: Errand<'a>,
    waits: Waits,
    at: At<'a>,
    offered: Vec<String>,
}

impl<'a> Session<'a> {
    /// A session greeting as `hello`, upgrading in place where `starttls`,
    /// signing in as `auth` says, for `errand`.
    #[must_use]
    pub const fn new(
        hello: &'a str,
        starttls: bool,
        auth: &'a Auth,
        errand: Errand<'a>,
        waits: Waits,
    ) -> Self {
        Self {
            hello,
            starttls,
            auth,
            errand,
            waits,
            at: At::Greeting,
            offered: Vec::new(),
        }
    }

    /// What to do after `reply`, the reply to what it did last; none after
    /// an upgrade.
    pub fn next(&mut self, reply: Option<&Reply>) -> Act {
        let Some(reply) = reply else {
            return self.upgraded();
        };
        match self.at {
            At::Greeting => self.expect(reply, 220, "greeted herald", Self::ehlo),
            At::Hello => self.hello(reply),
            At::StartingTls => self.expect(reply, 220, "answered STARTTLS", |_| Act::Upgrade),
            At::Authenticating => self.authenticated(reply),
            At::LoggingIn => self.logged_in(reply),
            At::Proving => self.expect(reply, 235, "refused herald's sign-in", Self::mail),
            At::Mail(message) => self.expect(reply, 250, "answered MAIL FROM", |session| {
                session.recipient(message, 0)
            }),
            At::Recipient(message, index) => self.recipient_answered(reply, message, index),
            At::Data(message) => self.expect(reply, 354, "answered DATA", |session| {
                session.at = At::Sent;
                Act::Data(stuffed(&message.written.message))
            }),
            At::Sent => self.expect(reply, 250, "answered the message", |_| landed()),
        }
    }

    fn ehlo(&mut self) -> Act {
        self.at = At::Hello;
        self.offered.clear();
        Act::Say(SecretText::plain(format!("EHLO {}\r\n", self.hello)))
    }

    fn upgraded(&mut self) -> Act {
        self.starttls = false;
        self.ehlo()
    }

    fn hello(&mut self, reply: &Reply) -> Act {
        if reply.code != 250 {
            return self.failed(reply, "answered EHLO");
        }
        self.offered = reply
            .lines
            .iter()
            .skip(1)
            .map(|line| line.to_ascii_uppercase())
            .collect();
        if self.starttls {
            if !self.offers("STARTTLS") {
                return Act::Quit(Sent::Refused(STRIPPED.to_owned()));
            }
            self.at = At::StartingTls;
            return Act::Say(SecretText::plain("STARTTLS\r\n"));
        }
        self.authenticate()
    }

    fn offers(&self, keyword: &str) -> bool {
        self.offered
            .iter()
            .any(|line| line.split(' ').next() == Some(keyword))
    }

    fn mechanisms(&self) -> impl Iterator<Item = &str> {
        self.offered
            .iter()
            .filter_map(|line| {
                line.strip_prefix("AUTH ")
                    .or_else(|| line.strip_prefix("AUTH="))
            })
            .flat_map(|mechanisms| mechanisms.split(' '))
    }

    fn size(&self) -> Option<usize> {
        self.offered.iter().find_map(|line| {
            let mut words = line.split(' ');
            if words.next() != Some("SIZE") {
                return None;
            }
            words.next()?.parse::<usize>().ok().filter(|most| *most > 0)
        })
    }

    fn authenticate(&mut self) -> Act {
        let auth = self.auth;
        let mechanism = auth.mechanism();
        if !self.mechanisms().any(|offered| offered == mechanism) {
            return Act::Quit(Sent::Refused(format!(
                "{SMTP} does not offer AUTH {mechanism}; set auth to a mechanism it offers"
            )));
        }
        self.at = match auth {
            Auth::Plain { .. } => At::Proving,
            Auth::Login { .. } | Auth::Xoauth2 { .. } => At::Authenticating,
        };
        Act::Say(auth.first())
    }

    fn authenticated(&mut self, reply: &Reply) -> Act {
        match (self.auth, reply.code) {
            (_, 235) => self.mail(),
            (Auth::Login { username, .. }, 334) => {
                self.at = At::LoggingIn;
                Act::Say(SecretText::plain(format!(
                    "{}\r\n",
                    encode_base64(username.as_bytes())
                )))
            }
            (Auth::Xoauth2 { .. }, 334) => {
                self.at = At::Proving;
                Act::Say(SecretText::plain("\r\n"))
            }
            _ => self.failed(reply, "refused herald's sign-in"),
        }
    }

    fn logged_in(&mut self, reply: &Reply) -> Act {
        match (self.auth, reply.code) {
            (Auth::Login { password, .. }, 334) => {
                self.at = At::Proving;
                Act::Say(
                    SecretText::secret(encoded(password, password.expose().as_bytes())).and("\r\n"),
                )
            }
            _ => self.failed(reply, "refused herald's sign-in"),
        }
    }

    fn mail(&mut self) -> Act {
        let Errand::Send(written, places) = self.errand else {
            return landed();
        };
        let length = written.message.len();
        let most = self.size();
        if let Some(most) = most.filter(|most| length > *most) {
            return Act::Quit(Sent::Refused(format!(
                "{SMTP} takes messages of at most {most} bytes, and this one is {length}; set max_bytes to at most {most}"
            )));
        }
        let utf8 = !written.sender.is_ascii() || written.to.iter().any(|to| !to.is_ascii());
        if utf8 && !self.offers("SMTPUTF8") {
            return Act::Quit(Sent::Refused(format!(
                "{SMTP} does not offer SMTPUTF8, which an address beyond ASCII needs (RFC 6531)"
            )));
        }
        let utf8 = if utf8 { " SMTPUTF8" } else { "" };
        let size = most.map_or_else(String::new, |_| format!(" SIZE={length}"));
        self.at = At::Mail(Message { written, places });
        Act::Say(SecretText::plain(format!(
            "MAIL FROM:<{}>{utf8}{size}\r\n",
            written.sender
        )))
    }

    fn recipient(&mut self, message: Message<'a>, index: usize) -> Act {
        if let Some(to) = message.written.to.get(index) {
            self.at = At::Recipient(message, index);
            return Act::Say(SecretText::plain(format!("RCPT TO:<{to}>\r\n")));
        }
        self.at = At::Data(message);
        Act::Say(SecretText::plain("DATA\r\n"))
    }

    fn recipient_answered(&mut self, reply: &Reply, message: Message<'a>, index: usize) -> Act {
        if matches!(reply.code, 250 | 251) {
            return self.recipient(message, index + 1);
        }
        let place = message
            .places
            .get(index)
            .map_or_else(String::new, Position::to_string);
        self.failed(
            reply,
            &format!("refused {place}, so herald sent the message to no one"),
        )
    }

    /// The act `then` gives where `reply` is `code`; the session ended for
    /// it else.
    fn expect(
        &mut self,
        reply: &Reply,
        code: u16,
        what: &str,
        then: impl FnOnce(&mut Self) -> Act,
    ) -> Act {
        if reply.code == code {
            then(self)
        } else {
            self.failed(reply, what)
        }
    }

    /// Ends the session for `reply`, not the one herald needs where the
    /// server `what`: a wait where it is transient, a refusal else.
    fn failed(&self, reply: &Reply, what: &str) -> Act {
        if reply.class() == 4 {
            return Act::Quit(Sent::RetryAfter(self.waits.outage));
        }
        Act::Quit(Sent::Refused(format!(
            "{SMTP} {what}, answering {}",
            reply.named()
        )))
    }
}

/// Ends the session with the step landed.
fn landed() -> Act {
    Act::Quit(Sent::Landed(Facts::default()))
}

/// `message`, its lines that start with a dot written with one more, and
/// the line `.` after it (RFC 5321 §4.5.2).
#[must_use]
pub fn stuffed(message: &str) -> String {
    let mut out = String::with_capacity(message.len() + 8);
    for line in message.split_inclusive("\r\n") {
        if line.starts_with('.') {
            out.push('.');
        }
        out.push_str(line);
    }
    if !out.ends_with("\r\n") {
        out.push_str("\r\n");
    }
    out.push_str(".\r\n");
    out
}
