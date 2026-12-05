//! What a key's placeholder stands in for while its config is checked: a
//! value of the shape the key's platform issues (ADR-0006).

/// A key whose platform issues its value, and the value of that shape the
/// config is checked with while a placeholder holds its place.
#[derive(Debug, Clone, Copy)]
pub struct StandIn {
    /// The key under the table, dotted, such as `channel` or
    /// `interactions.application`, a `*` step naming any one key; each
    /// item of a list written there too.
    pub key: &'static str,
    /// The value standing in for the config's `n`th placeholder, one of
    /// its shape for each `n`.
    pub value: fn(usize) -> String,
}

/// The `n`th of the values written as `width` decimal digits.
#[must_use]
pub fn digits(n: usize, width: usize) -> String {
    format!("{:0width$}", n + 1)
}

/// The `n`th of the values written as `width` hexadecimal digits.
#[must_use]
pub fn hex(n: usize, width: usize) -> String {
    format!("{:0width$x}", n + 1)
}

/// The `n`th of the names no platform issues, of letters, digits and `-`.
#[must_use]
pub fn named(n: usize) -> String {
    format!("unset-{}", n + 1)
}

/// The `n`th of the domains no one holds, under the reserved `.invalid`.
#[must_use]
pub fn domain(n: usize) -> String {
    format!("{}.invalid", named(n))
}

/// The `n`th of the email addresses no mail reaches, at a domain under the
/// reserved `.invalid`.
#[must_use]
pub fn address(n: usize) -> String {
    format!("{}@{}", named(n), domain(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_stand_in_is_of_its_shape_and_apart_from_the_next() {
        assert_eq!(digits(0, 17), "00000000000000001");
        assert_eq!(digits(41, 17), "00000000000000042");
        assert_eq!(hex(9, 4), "000a");
        assert_eq!(named(0), "unset-1");
        assert_eq!(domain(1), "unset-2.invalid");
        assert_eq!(address(2), "unset-3@unset-3.invalid");
    }
}
