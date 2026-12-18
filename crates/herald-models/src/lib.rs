//! The decision models herald may ask a closed-set question (ADR-0057):
//! TypeSafe's Jev, every server that speaks OpenAI's chat completions,
//! from a local Ollama to a hosted provider, and Anthropic's, Gemini's and
//! Amazon Bedrock's own APIs, and the models Cloudflare Workers AI and
//! Spin run beside herald (ADR-0059), each asked through
//! `lunarlight_llm`. Each ask carries the state as data and the questions
//! with the options the config wrote, and each answer is read within the
//! model's cap and held to those options.

use std::collections::BTreeMap;

use herald_core::{Answer, Question};
use herald_ports::Binding;
use lunarlight_http::{Request, Response};
use lunarlight_llm::{
    Api, Ask, Call, ChatFormat, Decide, Error, Inference, Judgement, Limits, Message, Provider,
    Questions, Schema,
};
use lunarlight_secret::Secret;

mod asked;
pub mod bedrock;

/// The most bytes of a model's answer read where its config names no
/// other cap.
pub const MOST_ANSWER: usize = 65_536;

/// The most tokens a model that takes a cap answers within where its
/// config names no other.
pub const MOST_TOKENS: u32 = 4096;

/// The name the JSON schema an answer holds to is sent under.
const SCHEMA_NAME: &str = "decisions";

/// The base a chat server's and Bedrock's API is first made at, whose own
/// constructor takes no base over plain HTTP away from this machine: each
/// is moved to its model's base at once, which the config allowed.
const MADE_AT: &str = "https://127.0.0.1";

/// How a model is spoken to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speaks {
    /// TypeSafe's System One API, `POST <base>/systemone`.
    TypeSafe,
    /// OpenAI's chat completions, `POST <base>/chat/completions`, with a
    /// JSON schema the answer holds to.
    OpenAi,
    /// Anthropic's Messages API, `POST <base>/messages`, with a JSON
    /// schema the answer holds to.
    Anthropic,
    /// Gemini's `POST <base>/models/<model>:generateContent`, with a JSON
    /// schema the answer holds to.
    Gemini,
    /// Amazon Bedrock's `POST <base>/model/<model>/converse`, with a JSON
    /// schema the answer holds to.
    Bedrock,
    /// Cloudflare Workers AI through a Worker's binding, with a JSON schema
    /// the answer holds to.
    WorkersAi,
    /// Spin's `llm` interface, asked in one prompt.
    Spin,
}

impl Speaks {
    /// The API it is asked through.
    #[must_use]
    pub const fn provider(self) -> Provider {
        match self {
            Self::TypeSafe => Provider::TypeSafe,
            Self::OpenAi => Provider::Chat,
            Self::Anthropic => Provider::Anthropic,
            Self::Gemini => Provider::Gemini,
            Self::Bedrock => Provider::Bedrock,
            Self::WorkersAi => Provider::WorkersAi,
            Self::Spin => Provider::Spin,
        }
    }

    /// Whether its host runs it beside herald, reached through a binding.
    #[must_use]
    pub const fn bound(self) -> bool {
        self.provider().bound()
    }

    /// How it is asked to hold its answer to the schema where its config
    /// names no `response_format`: a chat server the schema under its
    /// name, strictly, and Workers AI's binding the schema alone; none
    /// where its API holds the answer its own way.
    #[must_use]
    pub const fn format(self) -> Option<ChatFormat> {
        match self {
            Self::OpenAi => Some(ChatFormat::JsonSchema),
            Self::WorkersAi => Some(ChatFormat::SchemaAlone),
            Self::TypeSafe | Self::Anthropic | Self::Gemini | Self::Bedrock | Self::Spin => None,
        }
    }
}

/// A model herald may ask, as the config names it.
#[derive(Debug, Clone)]
pub struct Model {
    /// How it is spoken to.
    pub speaks: Speaks,
    /// The API's base, such as `https://api.typesafe.ai/v1`, which the
    /// config allowed: HTTPS, or plain HTTP on this machine or where it
    /// says `insecure = true`.
    pub base: String,
    /// The model's id, pinned, such as `jev-1.14.0`.
    pub model: String,
    /// Its key, where it takes one.
    pub key: Option<Secret<String>>,
    /// The header the key is sent in alone, where not its API's own way.
    pub header: Option<String>,
    /// How it is asked to hold its answer to the schema, where its API
    /// takes a format: a chat server and Workers AI's binding.
    pub format: Option<ChatFormat>,
    /// The most bytes of its answer read.
    pub most: usize,
    /// The most tokens it answers within, where its API takes a cap.
    pub tokens: u32,
    /// What its requests are signed with, where it is reached through
    /// Amazon Bedrock with no API key.
    pub aws: Option<bedrock::Keys>,
    /// The Worker's binding it is reached through, where it speaks Workers
    /// AI's binding.
    pub binding: Option<String>,
}

/// How a model is asked: a request sent to its API, or an inference its
/// host runs through a binding.
#[derive(Debug, Clone)]
pub enum Asked {
    /// The request sent, and the reading of its answer.
    Sent(Sent),
    /// What the host's model is asked, and the reading of its answer.
    Bound(Bound),
}

/// A request to a model's API, and the reading of its answer.
#[derive(Debug, Clone)]
pub struct Sent {
    reading: Reading,
    model: String,
}

/// How a request's answer is read: an answer held to the schema, or
/// TypeSafe's decision.
#[derive(Debug, Clone)]
enum Reading {
    Call(Call),
    Decide(Decide),
}

impl Sent {
    /// The request to send, left for its caller to sign where
    /// [`Model::signed_by`] names keys.
    #[must_use]
    pub const fn request(&self) -> &Request {
        match &self.reading {
            Reading::Call(call) => call.request(),
            Reading::Decide(decide) => decide.request(),
        }
    }

    /// The answer `response` holds to each question asked, by its id.
    ///
    /// # Errors
    ///
    /// Where the model's API refused the request, or its answer is longer
    /// than is read, not its API's JSON, a refusal, cut off, or not one of
    /// each question's options, as `lunarlight_llm` reads it.
    pub fn answers(&self, response: &Response) -> Result<BTreeMap<String, Answer>, Error> {
        match &self.reading {
            Reading::Call(call) => Ok(chosen(&call.read(response)?, &self.model)),
            Reading::Decide(decide) => {
                let decision = decide.read(response)?;
                let model = decision.model().unwrap_or(&self.model);
                Ok(decision
                    .answers()
                    .iter()
                    .filter_map(|(id, judgement)| match judgement {
                        Judgement::Choice {
                            choice,
                            probabilities,
                            ..
                        } => Some((
                            id.clone(),
                            Answer {
                                model: model.to_owned(),
                                choice: Some(choice.clone()),
                                probabilities: probabilities.clone(),
                            },
                        )),
                        _ => None,
                    })
                    .collect())
            }
        }
    }
}

/// What a host's model is asked through its binding, and the reading of
/// what it hands back.
#[derive(Debug, Clone)]
pub struct Bound {
    inference: Inference,
}

impl Bound {
    /// What the binding is handed.
    #[must_use]
    pub const fn inference(&self) -> &Inference {
        &self.inference
    }

    /// The answer `answered`, what the binding handed back, holds to each
    /// question asked, by its id.
    ///
    /// # Errors
    ///
    /// Where it is longer than is read, not what the host's model answers
    /// with, a refusal, cut off, or not one of each question's options, as
    /// `lunarlight_llm` reads it.
    pub fn answers(&self, answered: &[u8]) -> Result<BTreeMap<String, Answer>, Error> {
        Ok(chosen(
            &self.inference.read(answered)?,
            self.inference.model(),
        ))
    }
}

/// The option `answer`, the JSON object the model wrote and the schema
/// held, chose for each question, by its id, as the model the provider
/// names, or else as `model`.
fn chosen(answer: &lunarlight_llm::Answer, model: &str) -> BTreeMap<String, Answer> {
    let model = answer.model().unwrap_or(model);
    answer
        .value()
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(id, choice)| {
            Some((
                id.clone(),
                Answer {
                    model: model.to_owned(),
                    choice: Some(choice.as_str()?.to_owned()),
                    probabilities: BTreeMap::new(),
                },
            ))
        })
        .collect()
}

impl Model {
    /// The binding its host reaches it through, where its host runs it.
    #[must_use]
    pub fn binding(&self) -> Option<Binding<'_>> {
        match self.speaks {
            Speaks::WorkersAi => self.binding.as_deref().map(Binding::WorkersAi),
            Speaks::Spin => Some(Binding::SpinLlm),
            Speaks::TypeSafe
            | Speaks::OpenAi
            | Speaks::Anthropic
            | Speaks::Gemini
            | Speaks::Bedrock => None,
        }
    }

    /// What its requests are signed with, where it is reached through
    /// Amazon Bedrock with no API key: its caller signs each with AWS
    /// Signature Version 4 for `lunarlight_llm::BEDROCK_SERVICE`.
    #[must_use]
    pub fn signed_by(&self) -> Option<&bedrock::Keys> {
        self.aws
            .as_ref()
            .filter(|_| self.speaks == Speaks::Bedrock && self.key.is_none())
    }

    /// Its API: at its base, with its key, its answers read within its
    /// cap and held to the schema in its format; or the binding its host
    /// runs it through.
    ///
    /// # Errors
    ///
    /// Where its base is no URL of a host with no login, query or
    /// fragment, or its key is one no header carries as it is.
    pub fn api(&self) -> Result<Api, Error> {
        let api = match self.speaks {
            Speaks::TypeSafe => self.reached(Api::typesafe())?,
            Speaks::OpenAi => self.reached(Api::chat(MADE_AT)?)?,
            Speaks::Anthropic => self.reached(Api::anthropic())?,
            Speaks::Gemini => self.reached(Api::gemini())?,
            Speaks::Bedrock => self.reached(Api::bedrock(MADE_AT)?)?,
            Speaks::WorkersAi => Api::workers_ai(),
            Speaks::Spin => Api::spin(),
        };
        let api = api.limits(Limits::new().answer(self.most));
        Ok(match self.format {
            Some(format) => api.chat_format(format),
            None => api,
        })
    }

    /// `api` at its base, with its key in its header.
    fn reached(&self, api: Api) -> Result<Api, Error> {
        let api = api.at_allowing_http(&self.base)?;
        let api = match &self.key {
            Some(key) => api.key(key.clone())?,
            None => api,
        };
        Ok(match &self.header {
            Some(name) => api.key_header(name),
            None => api,
        })
    }

    /// How `questions` of `state` are asked, the state sent as data apart
    /// from the instructions, never as text an instruction may be written
    /// into.
    ///
    /// # Errors
    ///
    /// Where its [`api`](Self::api) cannot be had, or `lunarlight_llm`
    /// refuses what is asked: a model's id no provider names a model by,
    /// or no question.
    pub fn asked(&self, state: &str, questions: &[Question<'_>]) -> Result<Asked, Error> {
        let api = self.api()?;
        let reading = match self.speaks {
            Speaks::TypeSafe => Reading::Decide(api.decide(&self.questions(state, questions))?),
            Speaks::WorkersAi | Speaks::Spin => {
                return Ok(Asked::Bound(Bound {
                    inference: api.infer(&self.ask(state, questions)?)?,
                }));
            }
            Speaks::OpenAi | Speaks::Anthropic | Speaks::Gemini | Speaks::Bedrock => {
                Reading::Call(api.call(&self.ask(state, questions)?)?)
            }
        };
        Ok(Asked::Sent(Sent {
            reading,
            model: self.model.clone(),
        }))
    }

    /// What a model held to a JSON schema is asked: told the questions,
    /// sent the state as one JSON string, its answer held to the schema of
    /// each question's options.
    fn ask(&self, state: &str, questions: &[Question<'_>]) -> Result<Ask, Error> {
        let schema = Schema::new(asked::schema(questions))?.named(SCHEMA_NAME)?;
        Ok(Ask::new(self.model.as_str(), schema, self.tokens)
            .system(asked::told(questions))
            .message(Message::user(asked::sent(state))))
    }

    /// What TypeSafe is asked: each question a choice of its options, of
    /// `state`, sent as its own field.
    fn questions(&self, state: &str, questions: &[Question<'_>]) -> Questions {
        questions.iter().fold(
            Questions::new(self.model.as_str(), state),
            |asked, question| {
                let choice = question.options.as_map().iter().fold(
                    lunarlight_llm::Question::choice(question.instructions),
                    |choice, (key, meaning)| choice.option(key.as_str(), meaning.as_str()),
                );
                asked.question(question.id, choice)
            },
        )
    }
}

/// A server that speaks OpenAI's chat completions, by the name a config
/// gives it: its base where the config names none, and the header its key
/// goes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    /// Its name, as a config's `kind` names it.
    pub name: &'static str,
    /// Its base.
    pub base: &'static str,
    /// The header its key goes in, where it is not `Authorization: Bearer`.
    pub header: Option<&'static str>,
}

/// Every preset herald knows, the servers that run on a machine of the
/// operator's own first.
pub const PRESETS: [Preset; 19] = [
    Preset {
        name: "ollama",
        base: "http://127.0.0.1:11434/v1",
        header: None,
    },
    Preset {
        name: "llama-cpp",
        base: "http://127.0.0.1:9931/v1",
        header: None,
    },
    Preset {
        name: "lm-studio",
        base: "http://localhost:1234/v1",
        header: None,
    },
    Preset {
        name: "vllm",
        base: "http://localhost:8000/v1",
        header: None,
    },
    Preset {
        name: "localai",
        base: "http://localhost:8080/v1",
        header: None,
    },
    Preset {
        name: "jan",
        base: "http://127.0.0.1:1337/v1",
        header: None,
    },
    Preset {
        name: "koboldcpp",
        base: "http://localhost:5001/v1",
        header: None,
    },
    Preset {
        name: "gpt4all",
        base: "http://localhost:4891/v1",
        header: None,
    },
    Preset {
        name: "openai",
        base: "https://api.openai.com/v1",
        header: None,
    },
    Preset {
        name: "mistral",
        base: "https://api.mistral.ai/v1",
        header: None,
    },
    Preset {
        name: "openrouter",
        base: "https://openrouter.ai/api/v1",
        header: None,
    },
    Preset {
        name: "groq",
        base: "https://api.groq.com/openai/v1",
        header: None,
    },
    Preset {
        name: "together",
        base: "https://api.together.ai/v1",
        header: None,
    },
    Preset {
        name: "deepseek",
        base: "https://api.deepseek.com",
        header: None,
    },
    Preset {
        name: "cohere",
        base: "https://api.cohere.ai/compatibility/v1",
        header: None,
    },
    Preset {
        name: "azure",
        base: "",
        header: Some("api-key"),
    },
    Preset {
        name: "scaleway",
        base: "https://api.scaleway.ai/v1",
        header: None,
    },
    Preset {
        name: "huggingface",
        base: "https://router.huggingface.co/v1",
        header: None,
    },
    Preset {
        name: WORKERS_AI,
        base: "",
        header: None,
    },
];

/// The preset reaching Workers AI's REST API, and with a binding, the
/// models Workers AI runs beside herald.
pub const WORKERS_AI: &str = "workers-ai";

/// The preset named `name`.
#[must_use]
pub fn named(name: &str) -> Option<Preset> {
    PRESETS.into_iter().find(|preset| preset.name == name)
}

#[cfg(test)]
mod tests;
