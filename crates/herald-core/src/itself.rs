//! What herald says of itself: its version and where it lives.

/// herald's version, as a literal `concat!` takes.
#[macro_export]
macro_rules! version {
    () => {
        env!("CARGO_PKG_VERSION")
    };
}

/// herald's repository, as a literal `concat!` takes.
#[macro_export]
macro_rules! repository {
    () => {
        "https://github.com/nightworksio/herald"
    };
}

/// herald's version.
pub const VERSION: &str = version!();

/// The `User-Agent` every request herald sends carries: herald, its version
/// and its repository (ADR-0003).
pub const USER_AGENT: &str = concat!("herald/", version!(), " (+", repository!(), ")");

/// herald's name, as it names itself to other software.
pub const NAME: &str = "herald";

/// Where herald's mark, the PNG it is known by, is served under the
/// server's base (ADR-0141).
pub const MARK: &str = "/mark.png";

/// How a recorded request or the gallery shows herald's version, so neither
/// changes with the version that sent it.
pub const VERSION_SHOWN: &str = "«version»";

/// `text` with herald's version shown as [`VERSION_SHOWN`].
#[must_use]
pub fn unversioned(text: &str) -> String {
    text.replace(VERSION, VERSION_SHOWN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_shown_by_its_placeholder() {
        assert_eq!(
            unversioned(&format!("herald/{VERSION} (+{})", repository!())),
            "herald/«version» (+https://github.com/nightworksio/herald)"
        );
        assert_eq!(unversioned("herald"), "herald");
    }
}
