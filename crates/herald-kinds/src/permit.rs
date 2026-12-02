//! What a kind may do at its platform: each permission it uses, what for,
//! why and when, the requests that use it, the hosts it calls and what its
//! requests carry (ADR-0100).

use std::fmt;

use herald_ports::Method;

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
    /// The requests that use it.
    pub calls: &'static [Call],
}

/// When a config needs a permission, read from the table of the
/// destination or source, and of each route to it.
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
    /// Where each of these holds.
    All(&'static [When]),
    /// Where one of these holds.
    Any(&'static [When]),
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

/// What a permit names where the platform's documentation names no
/// permission for its requests.
pub const UNDOCUMENTED: &str = "not documented by the platform";

/// The path of a request whose whole URL is a secret, such as a webhook's:
/// the start of the secret's redacted form.
pub const SECRET_URL: &str = herald_ports::REDACTED;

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
        Some((&"*", rest)) => std::iter::successors(rest_of(parts), |after| rest_of(after))
            .any(|after| fits(rest, after)),
        Some((&segment, rest)) => parts.split_first().is_some_and(|(&part, more)| {
            (part == segment || segment == "{}" && !part.is_empty()) && fits(rest, more)
        }),
    }
}

impl When {
    /// Whether a config whose keys read as `read` says needs it: `read`
    /// answers a dotted key's value, `Some("true")` for a table, `None`
    /// where it is not set.
    #[must_use]
    pub fn holds(&self, read: &dyn Fn(&str) -> Option<String>) -> bool {
        match self {
            Self::Always => true,
            Self::Set(key) => read(key).is_some_and(|value| value != "false"),
            Self::Is(key, wanted) => read(key).is_some_and(|value| value == *wanted),
            Self::Unset(key) => read(key).is_none(),
            Self::All(each) => each.iter().all(|when| when.holds(read)),
            Self::Any(each) => each.iter().any(|when| when.holds(read)),
        }
    }
}

impl fmt::Display for When {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Always => f.write_str("always"),
            Self::Set(key) => write!(f, "`{key}` set"),
            Self::Is(key, wanted) => write!(f, "`{key} = \"{wanted}\"`"),
            Self::Unset(key) => write!(f, "`{key}` unset"),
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

/// What follows the first of `parts`, where there is one.
fn rest_of<'a>(parts: &'a [&'a str]) -> Option<&'a [&'a str]> {
    parts.split_first().map(|(_, rest)| rest)
}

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
