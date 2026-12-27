//! What an inbound request carries to say who sent it.

/// The token an `Authorization` header's value carries under the bearer
/// scheme, its scheme named in any case, where it carries one that is not
/// empty.
#[must_use]
pub fn bearer(authorization: &str) -> Option<&str> {
    let (scheme, token) = authorization.split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && !token.is_empty()).then_some(token)
}

#[cfg(test)]
mod tests;
