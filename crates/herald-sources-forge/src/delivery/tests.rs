use crate::Forge;

const RELEASE: &[u8] = include_bytes!("../../fixtures/github/release-event.reference.json");

#[test]
fn only_a_release_s_delivery_holds_a_release() {
    let released = |event: &str, payload: &[u8]| {
        Forge::GitHub
            .delivered((&[("x-github-event", event)], payload))
            .unwrap()
            .released()
    };
    assert_eq!(
        released("release", RELEASE).unwrap().source().path(),
        "cli/cli"
    );
    assert!(released("star", b"{}").is_none());
}
