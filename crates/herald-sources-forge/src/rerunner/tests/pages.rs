//! The pages a sign-in sends a person to.

use super::*;

#[test]
fn a_page_is_on_the_web_root_only_over_https_at_its_own_origin() {
    assert!(on_web(
        "https://github.com/login/device",
        "https://github.com"
    ));
    assert!(!on_web(
        "http://ghes.example/login/device",
        "http://ghes.example"
    ));
    assert!(!on_web("not a page", "not a root"));
    assert!(!on_web(
        "https://evil.example/login/device",
        "https://github.com"
    ));
}
