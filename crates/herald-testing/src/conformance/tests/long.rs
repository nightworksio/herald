use super::super::long::long;
use super::{Fault, refused};

/// Whether `name` starts as every long name does.
pub(super) fn is_long(name: &str) -> bool {
    name.starts_with(&long(""))
}

#[test]
fn a_store_that_breaks_its_promises_on_records_of_long_names_is_refused() {
    let listed =
        "what projects of long names last announced was not listed once each, as written last";
    let forgotten = "a project of a long name whose latest was forgotten was still kept, or another went with it";
    refused(&[
        (
            Fault::ListsLongSubscribersTwice,
            "the subscribers of long names of a project of one were not held once each",
        ),
        (
            Fault::KeepsLongSubscribers,
            "a subscriber of a long name removed was still held, or another went with them",
        ),
        (Fault::ListsLongLatestTwice, listed),
        (Fault::KeepsForgottenLongLatest, forgotten),
        (Fault::ForgetsEveryLongLatest, forgotten),
    ]);
}
