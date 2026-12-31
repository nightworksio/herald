use std::borrow::Cow;

use super::trimmed;
use crate::profile::{Markup, Measure};
use crate::{Room, chunk, convert};

#[test]
fn a_title_over_two_lines_loses_the_blanks_that_end_its_first() {
    for (written, read) in [
        ("[a](b \"d \ne\")", "[a](b \"d\ne\")"),
        ("[a](b 'd\t\ne')", "[a](b 'd\ne')"),
        ("[a](b (d \t\ne))", "[a](b (d\ne))"),
        ("[a](b\t\"d \r\ne \rf\")", "[a](b\t\"d\r\ne\rf\")"),
        ("[a](b\n\"d \ne\")", "[a](b\n\"d\ne\")"),
        ("[a](b \r\n\"d \ne\")", "[a](b \r\n\"d\ne\")"),
        ("> [a](b\n>\"d \n> e\")", "> [a](b\n>\"d\n> e\")"),
        ("[a](b \"c \\\" d \ne\")", "[a](b \"c \\\" d\ne\")"),
        ("[a](b \"c'd) \ne\")", "[a](b \"c'd)\ne\")"),
    ] {
        assert_eq!(trimmed(written), read);
    }
}

#[test]
fn a_line_no_title_may_be_open_at_keeps_the_blanks_that_end_it() {
    for written in [
        "a \"b  \nc\"",
        "a (b) \"c  \nd\"",
        "[a](b)  \nc",
        "[a](b \"c\")  \nd",
        "[a](b 'c')  \nd",
        "[a](b (c))  \nd",
        "[a](b \"c\\\\\")  \nd",
        "[a](b) it's  \nc",
        "[a](b \"c\n\nd  \ne",
        "[a](b \"c\n \nd  \ne",
        "[a](b)\n\n\"c  \nd\"",
        "[a](b)\n\n[c] \"d  \ne\"",
        "[a](b)\n\n(c) \"d  \ne\"",
    ] {
        assert_eq!(trimmed(written), written);
    }
}

#[test]
fn text_without_a_link_is_read_as_it_is() {
    assert!(matches!(trimmed("a \"b  \nc\""), Cow::Borrowed(_)));
}

#[test]
fn a_link_whose_title_is_over_two_lines_is_converted_and_cut() {
    let room = Room {
        measure: Measure::Chars,
        first: 100,
        rest: 100,
    };
    for written in [
        "[a](https://b.example \"d \ne\")",
        "[^](mp;\t\"draft\t\n`\")^",
    ] {
        let converted = convert(written, Markup::PLAIN);
        assert_eq!(chunk(written, Markup::PLAIN, room), [converted]);
    }
}
