use lunarlight_http::{Headers, Response};

use super::*;

fn answered(fields: &[&str]) -> Response {
    Response::new(
        200,
        Headers::received(fields.iter().map(|field| ("Link", *field))),
        Vec::new(),
    )
}

fn next_of(field: &str) -> Option<String> {
    next(&answered(&[field]))
}

#[test]
fn the_next_page_is_the_target_of_a_link_whose_rel_is_next() {
    assert_eq!(
        next_of("<https://a.example/x?page=2>; rel=\"next\""),
        Some("https://a.example/x?page=2".to_owned())
    );
    assert_eq!(
        next_of(
            "<https://a.example/x?page=1>; rel=\"prev\", <https://a.example/x?page=3>; rel=\"next\""
        ),
        Some("https://a.example/x?page=3".to_owned())
    );
}

#[test]
fn a_rel_lists_relation_types_split_at_spaces() {
    assert_eq!(next_of("<a>; rel=\"next last\""), Some("a".to_owned()));
    assert_eq!(next_of("<a>; rel=\"last  next\""), Some("a".to_owned()));
    assert_eq!(next_of("<a>; rel=\"nextpage\""), None);
    assert_eq!(next_of("<a>; rel=\"last\", <b>; rel=\"prev\""), None);
}

#[test]
fn a_rel_may_be_a_token_unquoted() {
    assert_eq!(next_of("<a>;rel=next"), Some("a".to_owned()));
    assert_eq!(
        next_of("<a> ; rel = next , <b>; rel=last"),
        Some("a".to_owned())
    );
    assert_eq!(next_of("<a>;rel=next;type=x"), Some("a".to_owned()));
    assert_eq!(next_of("<a>;rel=next,<b>;rel=last"), Some("a".to_owned()));
    assert_eq!(
        next_of("<a>; rel=\"prev\", <b>; title=\"x\"; REL = \"first next\""),
        Some("b".to_owned())
    );
}

#[test]
fn a_rel_and_its_relation_types_are_read_in_any_case() {
    assert_eq!(next_of("<a>; Rel=\"Next\""), Some("a".to_owned()));
    assert_eq!(next_of("<a>; REL=NEXT"), Some("a".to_owned()));
}

#[test]
fn other_parameters_may_stand_around_a_rel() {
    assert_eq!(
        next_of("<a>; title=\"page; two, \\\"next\\\"\"; rel=\"next\"; type=\"application/json\""),
        Some("a".to_owned())
    );
    assert_eq!(next_of("<a>; title=\"rel=next\""), None);
    assert_eq!(next_of("<a>; anchor; rel=next"), Some("a".to_owned()));
}

#[test]
fn only_a_links_first_rel_counts() {
    assert_eq!(next_of("<a>; rel=\"last\"; rel=\"next\""), None);
    assert_eq!(
        next_of("<a>; rel=\"next\"; rel=\"last\""),
        Some("a".to_owned())
    );
}

#[test]
fn a_comma_inside_a_target_or_a_quoted_string_does_not_end_a_link() {
    assert_eq!(
        next_of("<https://a.example/x?ids=1,2&page=2>; rel=\"next\""),
        Some("https://a.example/x?ids=1,2&page=2".to_owned())
    );
    assert_eq!(
        next_of("<a>; title=\"one, <b>; rel=next\", <c>; rel=next"),
        Some("c".to_owned())
    );
}

#[test]
fn a_link_written_otherwise_is_passed_over_to_the_next() {
    assert_eq!(next_of("rel=\"next\""), None);
    assert_eq!(next_of("garbled"), None);
    assert_eq!(next_of("<a"), None);
    assert_eq!(next_of("<a>; rel=\"next"), None);
    assert_eq!(next_of("<a>; =next, <b>; rel=next"), Some("b".to_owned()));
    assert_eq!(next_of("<a,b> x, <c>; rel=next"), Some("c".to_owned()));
    assert_eq!(next_of("x \"<a>, y\", <c>; rel=next"), Some("c".to_owned()));
    assert_eq!(next_of("<a>; rel=, <b>; rel=next"), Some("b".to_owned()));
    assert_eq!(next_of("x <y, <b>; rel=next"), Some("b".to_owned()));
    assert_eq!(
        next_of("x \", <b>; rel=next , y\", <c>; rel=last"),
        Some("b".to_owned())
    );
    assert_eq!(
        next_of("x \"a\\\" , y\", <c>; rel=next"),
        Some("c".to_owned())
    );
}

#[test]
fn every_link_field_line_is_read_in_its_order() {
    assert_eq!(
        next(&answered(&["<a>; rel=\"prev\"", "<b>; rel=\"next\""])),
        Some("b".to_owned())
    );
    assert_eq!(next(&answered(&[])), None);
}

#[test]
fn a_link_names_its_target_and_whether_it_relates_so() {
    let read: Vec<Link<'_>> = links(" , <a>; rel=\"x\\\"y next\", <b>").collect();
    assert_eq!(read.len(), 2);
    assert_eq!(read[0].target, "a");
    assert!(read[0].relates("next"));
    assert!(read[0].relates("x\"y"));
    assert!(!read[0].relates("x"));
    assert_eq!(read[1].target, "b");
    assert!(!read[1].relates("next"));
}

#[test]
fn the_next_page_is_followed_at_the_page_s_origin_alone_and_none_ends_the_listing() {
    let after = |field: &str| next_page(&answered(&[field]), "https://a.example/x");
    assert_eq!(
        after("</x?page=2>; rel=\"next\""),
        Some(NextPage::At("https://a.example/x?page=2".to_owned()))
    );
    assert_eq!(
        after("<https://b.example/x?page=2>; rel=\"next\""),
        Some(NextPage::Unfollowed)
    );
    assert_eq!(after("</x?page=1>; rel=\"prev\""), None);
}
