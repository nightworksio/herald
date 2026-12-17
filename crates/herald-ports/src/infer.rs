use std::fmt;
use std::future::Future;

use lunarlight_llm::{Error, Inference};

use crate::erased::Boxed;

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

/// A model a host runs itself.
pub trait Infer: Sync {
    /// What the model hands back for `inference`: Workers AI's answer
    /// written as JSON, or the text Spin's model generated, at most the
    /// bytes `inference` reads.
    ///
    /// # Errors
    ///
    /// What the host threw, as [`Inference::failed`] reads it, and an
    /// answer longer than `inference` reads.
    fn infer(&self, inference: &Inference) -> impl Future<Output = Result<Vec<u8>, Error>> + Send;
}

/// [`Infer`] as a trait object: every `Infer` is one.
pub trait DynInfer: Sync + Send + fmt::Debug {
    /// What the model hands back for `inference`.
    fn infer_boxed<'a>(&'a self, inference: &'a Inference) -> Boxed<'a, Result<Vec<u8>, Error>>;
}

impl<I: Infer + Send + fmt::Debug> DynInfer for I {
    fn infer_boxed<'a>(&'a self, inference: &'a Inference) -> Boxed<'a, Result<Vec<u8>, Error>> {
        Box::pin(self.infer(inference))
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_llm::{Api, Ask, Message, Schema};
    use serde_json::json;

    use super::*;

    #[derive(Debug)]
    struct Echo;

    impl Infer for Echo {
        fn infer(
            &self,
            inference: &Inference,
        ) -> impl Future<Output = Result<Vec<u8>, Error>> + Send {
            std::future::ready(Ok(inference.model().as_bytes().to_vec()))
        }
    }

    #[test]
    fn a_host_s_model_answers_through_its_trait_object() {
        let schema = Schema::new(json!({
            "type": "object",
            "properties": {},
            "required": [],
            "additionalProperties": false
        }))
        .unwrap();
        let inference = Api::workers_ai()
            .infer(&Ask::new("m", schema, 1).message(Message::user("asked")))
            .unwrap();
        let erased: &dyn DynInfer = &Echo;
        let answered = pollster::block_on(erased.infer_boxed(&inference));
        assert_eq!(answered, Ok(b"m".to_vec()));
    }

    #[test]
    fn a_binding_is_named_as_its_host_names_it() {
        assert_eq!(
            Binding::WorkersAi("AI").to_string(),
            "the Workers AI binding AI"
        );
        assert_eq!(Binding::SpinLlm.to_string(), "Spin's llm interface");
    }
}
