use super::*;

#[test]
fn a_text_that_is_no_toml_is_refused_as_toml_edit_says() {
    assert_eq!(
        document("[a").unwrap_err(),
        "[a".parse::<DocumentMut>().unwrap_err().to_string()
    );
}
