use std::fmt;

/// A model a host runs itself, reached through its binding rather than a
/// URL (ADR-0059).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Binding<'a> {
    /// Cloudflare Workers AI, through the Worker's binding of this name.
    WorkersAi(&'a str),
    /// Spin's `llm` interface.
    SpinLlm,
}

impl fmt::Display for Binding<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WorkersAi(name) => write!(f, "the Workers AI binding {name}"),
            Self::SpinLlm => f.write_str("Spin's llm interface"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_binding_is_named_as_its_host_names_it() {
        assert_eq!(
            Binding::WorkersAi("AI").to_string(),
            "the Workers AI binding AI"
        );
        assert_eq!(Binding::SpinLlm.to_string(), "Spin's llm interface");
    }
}
