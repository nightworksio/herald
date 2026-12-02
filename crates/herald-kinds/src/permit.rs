//! What a kind may do at its platform: each permission it uses, what for,
//! why and when, the requests that use it, the hosts it calls and what its
//! requests carry (ADR-0100).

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
    /// Where each of these holds.
    All(&'static [When]),
}

/// A request a kind makes: its method, and its path with each `{}` one
/// segment of any value and a trailing `*` any rest; [`SECRET_URL`] where
/// the whole URL is a secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Call {
    /// The method.
    pub method: &'static str,
    /// The path.
    pub path: &'static str,
}

/// The path of a request whose whole URL is a secret, such as a webhook's:
/// the start of the secret's redacted form.
pub const SECRET_URL: &str = herald_ports::REDACTED;

impl Call {
    /// Whether a request of `method` to `path` is this call; `path` is the
    /// redacted URL where the whole URL is a secret.
    #[must_use]
    pub fn matches(&self, method: &str, path: &str) -> bool {
        self.method == method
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
    let mut parts = path.split('/');
    for want in pattern.split('/') {
        if want == "*" {
            return true;
        }
        match parts.next() {
            Some(part) if want == "{}" && !part.is_empty() => {}
            Some(part) if part == want => {}
            _ => return false,
        }
    }
    parts.next().is_none()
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
            Self::All(each) => each.iter().all(|when| when.holds(read)),
        }
    }
}

#[cfg(test)]
mod tests;
