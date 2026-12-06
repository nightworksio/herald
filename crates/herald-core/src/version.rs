/// Whether `version` has a pre-release part, as semantic versioning writes
/// one: a numeric version, a hyphen, and an identifier, as in `v1.2.0-rc.1`.
/// A leading `v` and any build metadata after `+` are ignored.
#[must_use]
pub fn prerelease_version(version: &str) -> bool {
    let version = version.strip_prefix(['v', 'V']).unwrap_or(version);
    let version = version.split('+').next().unwrap_or_default();
    let Some((number, pre)) = version.split_once('-') else {
        return false;
    };
    let numeric = number
        .split('.')
        .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()));
    numeric && !pre.is_empty()
}

/// Whether `version`, as PEP 440 writes a Python package's version, is a
/// pre-release: one with a pre-release segment, `a`, `b`, `rc` or their
/// alternative spellings, or a development release segment, `dev`. Case,
/// a leading `v` and a local segment after `+` are ignored.
#[must_use]
pub fn pep440_prerelease(version: &str) -> bool {
    let version = version.trim().to_ascii_lowercase();
    let public = version.split('+').next().unwrap_or_default();
    let public = public.strip_prefix('v').unwrap_or(public);
    let release = public
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '!'))
        .unwrap_or(public.len());
    let (number, rest) = public.split_at(release);
    if !number.starts_with(|c: char| c.is_ascii_digit()) {
        return false;
    }
    let rest = rest.trim_start_matches(['-', '_', '.']);
    PRE_RELEASE_SEGMENTS
        .iter()
        .any(|segment| rest.starts_with(segment))
        || rest.contains("dev")
}

/// How PEP 440 begins a pre-release segment: `a` and `alpha`, `b` and
/// `beta`, `c`, `rc`, `pre` and `preview`.
const PRE_RELEASE_SEGMENTS: [&str; 5] = ["a", "b", "c", "rc", "pre"];

/// Whether `name`, a reference such as a deployment's, reads as a version:
/// an optional leading `v`, two or more numbers joined by `.`, and any
/// pre-release part after `-` or build metadata after `+`, as in `v1.2`,
/// `1.2.3` or `v1.2.0-rc.1`.
#[must_use]
pub fn version_named(name: &str) -> bool {
    let name = name.strip_prefix(['v', 'V']).unwrap_or(name);
    let name = name.split('+').next().unwrap_or_default();
    let number = name.split_once('-').map_or(name, |(number, _)| number);
    let parts: Vec<&str> = number.split('.').collect();
    parts.len() >= 2
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_with_a_pre_release_part_is_a_pre_release() {
        for version in ["1.0.0-rc.1", "v2.0.0-beta", "V0.1-alpha+build.5", "3-dev"] {
            assert!(prerelease_version(version), "{version}");
        }
    }

    #[test]
    fn a_reference_of_two_or_more_numbers_reads_as_a_version() {
        for name in [
            "v1.2",
            "1.2.3",
            "V2.0.0-rc.1",
            "v1.2.3+build.7",
            "2026.12.05",
        ] {
            assert!(version_named(name), "{name}");
        }
        for name in [
            "main",
            "v1",
            "1",
            "release-1.2",
            "v1..2",
            "1.2a",
            "",
            "v",
            "refs/tags/v1.2",
        ] {
            assert!(!version_named(name), "{name}");
        }
    }

    #[test]
    fn anything_else_is_not() {
        for version in [
            "1.0.0",
            "v1.2.3+build-7",
            "nightly",
            "release-2026",
            "1.2.3-",
            "1..2-rc",
            "-rc",
            "",
        ] {
            assert!(!prerelease_version(version), "{version}");
        }
    }

    #[test]
    fn a_pep_440_version_with_a_pre_release_or_development_segment_is_a_pre_release() {
        for version in [
            "1.0a1",
            "1.0.0rc1",
            "2.0b2",
            "1.0c1",
            "1.0-alpha.1",
            "1.0_preview2",
            "V1.0.RC1",
            "1.0.dev3",
            "1.0.post1.dev2",
            "1!2.0rc1+local.7",
        ] {
            assert!(pep440_prerelease(version), "{version}");
        }
        for version in [
            "1.0",
            "1.0.0",
            "1.0.post1",
            "1.0-1",
            "1.0.rev2",
            "2!1.0",
            "1.0+dev.3",
            "nightly",
            "",
        ] {
            assert!(!pep440_prerelease(version), "{version}");
        }
    }
}
