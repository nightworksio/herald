//! A list of names as herald's messages say it.

/// `names`, each in double quotes and joined by ", "; "none" where there
/// are none.
#[must_use]
pub fn quoted_list(names: &[&str]) -> String {
    if names.is_empty() {
        return "none".to_owned();
    }
    names
        .iter()
        .map(|name| format!("\"{name}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::quoted_list;

    #[test]
    fn each_name_is_quoted_and_joined() {
        assert_eq!(quoted_list(&["app", "dev"]), "\"app\", \"dev\"");
        assert_eq!(quoted_list(&["app"]), "\"app\"");
    }

    #[test]
    fn no_name_is_said_as_none() {
        assert_eq!(quoted_list(&[]), "none");
    }
}
