//! What a kind may do at its platform: each permission it uses, what for,
//! why and when, the requests that use it, the hosts it calls and what its
//! requests carry (ADR-0100).

use std::fmt;

use lunarlight_http::Method;

use crate::Job;

/// One permission, scope or role a kind uses at its platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Permit {
    /// What herald does with it.
    pub feature: &'static str,
    /// The permissions, scopes or roles, as the platform names them, any
    /// one of which grants it; none where the credential alone is enough.
    pub platform_permission: &'static [&'static str],
    /// Why the platform asks for it.
    pub why: &'static str,
    /// The pages of the platform's own documentation that name it.
    pub documented: &'static [&'static str],
    /// When a config needs it.
    pub when: When,
    /// Which credential makes its requests in a GitHub Actions job, and
    /// what the job's `permissions:` grants its own token for them.
    pub job: Job,
    /// The requests that use it.
    pub calls: &'static [Call],
}

/// When a config needs a permission, read from the table of the
/// destination or source and of each route to it, and for a source from
/// each view naming it as `view.<key>`, each merge queue merging in it as
/// `merge_queue.<key>` and each rule watching a view naming it as
/// `rule.<key>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// Always.
    Always,
    /// Where the key, dotted through tables, is set and not `false`.
    Set(&'static str),
    /// Where the key, dotted through tables, is set to this string.
    Is(&'static str, &'static str),
    /// Where the key, dotted through tables, is not set.
    Unset(&'static str),
    /// Where the key, dotted through tables, is a list holding this string.
    Has(&'static str, &'static str),
    /// Where what this names holds, which no config decides: needed, and
    /// said to depend on it.
    Depends(&'static str),
    /// Where each of these holds.
    All(&'static [When]),
    /// Where one of these holds.
    Any(&'static [When]),
}

/// How a config sets a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Setting {
    /// A string as it is written, anything else but a list or a table as
    /// TOML writes it.
    Text(String),
    /// A list, each string of it as it is written.
    List(Vec<String>),
    /// A table.
    Table,
}

/// Whether a config needs a permission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// It does not.
    No,
    /// It does.
    Yes,
    /// It does where each of these holds, which no config decides.
    Depends(Vec<&'static str>),
}

/// A host a kind calls, and when a config has it call there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Host {
    /// Its origin, with `{key}` where a key of the config names it and
    /// `{key=default}` where the key has a default.
    pub origin: &'static str,
    /// When a config has the kind call it.
    pub when: When,
}

/// What a kind declares it may do at its platform: its permits, the hosts
/// it calls and what its requests carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Declared {
    /// The kind's name, as `kind` writes it.
    pub kind: &'static str,
    /// Each permission it uses.
    pub permits: &'static [Permit],
    /// Each host it calls.
    pub hosts: &'static [Host],
    /// What its requests carry.
    pub carries: &'static [&'static str],
}

/// A request a kind makes: its method, and its path with each `{}` one
/// segment of any value, a trailing `*` any rest and a `*` between
/// segments one or more segments; [`SECRET_URL`] where
/// the whole URL is a secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Call {
    /// The method.
    pub method: Method,
    /// The path.
    pub path: &'static str,
}

/// A request of `method` to `path`.
#[must_use]
pub const fn call(method: Method, path: &'static str) -> Call {
    Call { method, path }
}

/// Where a route pins: it sets `pin`, or it is a living route, as each
/// board's is, and sets none (ADR-0056).
pub const PINS: When = When::Any(&[
    When::Set("pin"),
    When::All(&[When::Set("living"), When::Unset("pin")]),
]);

/// What a permit names where the platform's documentation names no
/// permission for its requests.
pub const UNDOCUMENTED: &str = "not documented by the platform";

/// The path of a request whose whole URL is a secret, such as a webhook's:
/// the start of the secret's redacted form.
pub const SECRET_URL: &str = lunarlight_secret::REDACTED_PREFIX;

impl Call {
    /// Whether a request of `method` to `path` is this call; `path` is the
    /// redacted URL where the whole URL is a secret.
    #[must_use]
    pub fn matches(&self, method: &str, path: &str) -> bool {
        self.method.as_str() == method
            && if self.path == SECRET_URL {
                path.starts_with(SECRET_URL)
            } else {
                shaped(self.path, path)
            }
    }
}

/// Whether one of `permits` names a request of `method` to `path`.
#[must_use]
pub fn declares(permits: &[Permit], method: &str, path: &str) -> bool {
    permits
        .iter()
        .flat_map(|permit| permit.calls)
        .any(|call| call.matches(method, path))
}

/// Whether `path` takes the shape of `pattern`.
fn shaped(pattern: &str, path: &str) -> bool {
    let want: Vec<&str> = pattern.split('/').collect();
    let parts: Vec<&str> = path.split('/').collect();
    fits(&want, &parts)
}

/// Whether `parts` fit `want`: `{}` one segment of any value, a trailing
/// `*` any rest, and a `*` before more of `want` one or more segments.
fn fits(want: &[&str], parts: &[&str]) -> bool {
    match want.split_first() {
        None => parts.is_empty(),
        Some((&"*", [])) => true,
        Some((&"*", rest)) => {
            (1..=parts.len()).any(|skip| parts.get(skip..).is_some_and(|after| fits(rest, after)))
        }
        Some((&segment, rest)) => parts.split_first().is_some_and(|(&part, more)| {
            (part == segment || segment == "{}" && !part.is_empty()) && fits(rest, more)
        }),
    }
}

impl When {
    /// Whether a config whose keys read as `read` says needs it: `read`
    /// answers how the config sets a dotted key, `None` where it does not.
    #[must_use]
    pub fn holds(&self, read: &dyn Fn(&str) -> Option<Setting>) -> bool {
        self.decide(read) != Decision::No
    }

    /// Whether a config whose keys read as `read` needs it, and what it
    /// depends on where no config decides it.
    #[must_use]
    pub fn decide(&self, read: &dyn Fn(&str) -> Option<Setting>) -> Decision {
        let known = |held: bool| if held { Decision::Yes } else { Decision::No };
        match self {
            Self::Always => Decision::Yes,
            Self::Set(key) => {
                known(read(key).is_some_and(|value| value != Setting::Text("false".to_owned())))
            }
            Self::Is(key, wanted) => {
                known(read(key).is_some_and(|value| value == Setting::Text((*wanted).to_owned())))
            }
            Self::Unset(key) => known(read(key).is_none()),
            Self::Has(key, item) => known(
                matches!(read(key), Some(Setting::List(items)) if items.iter().any(|held| held == item)),
            ),
            Self::Depends(what) => Decision::Depends(vec![what]),
            Self::All(each) => all(each.iter().map(|when| when.decide(read))),
            Self::Any(each) => any(each.iter().map(|when| when.decide(read))),
        }
    }
}

/// What a config decides where each of `decided` must hold.
fn all(decided: impl Iterator<Item = Decision>) -> Decision {
    let mut depends = Vec::new();
    for decision in decided {
        match decision {
            Decision::No => return Decision::No,
            Decision::Yes => {}
            Decision::Depends(on) => depends.extend(on),
        }
    }
    if depends.is_empty() {
        Decision::Yes
    } else {
        Decision::Depends(depends)
    }
}

/// What a config decides where one of `decided` must hold.
fn any(decided: impl Iterator<Item = Decision>) -> Decision {
    let mut depends = Vec::new();
    for decision in decided {
        match decision {
            Decision::No => {}
            Decision::Yes => return Decision::Yes,
            Decision::Depends(on) => depends.extend(on),
        }
    }
    if depends.is_empty() {
        Decision::No
    } else {
        Decision::Depends(depends)
    }
}

impl fmt::Display for When {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Always => f.write_str("always"),
            Self::Set(key) => write!(f, "`{key}` set"),
            Self::Is(key, wanted) => write!(f, "`{key} = \"{wanted}\"`"),
            Self::Unset(key) => write!(f, "`{key}` unset"),
            Self::Has(key, item) => write!(f, "`{key}` has \"{item}\""),
            Self::Depends(what) => write!(f, "depends on {what}"),
            Self::All(each) => joined(f, each, " and "),
            Self::Any(each) => {
                f.write_str("(")?;
                joined(f, each, " or ")?;
                f.write_str(")")
            }
        }
    }
}

#[cfg(test)]
mod tests;

/// Each of `each`, written with `between` between them.
fn joined(f: &mut fmt::Formatter<'_>, each: &[When], between: &str) -> fmt::Result {
    for (at, when) in each.iter().enumerate() {
        if at > 0 {
            f.write_str(between)?;
        }
        write!(f, "{when}")?;
    }
    Ok(())
}
