//! Whatever a model answers, reading it never panics: each kind's answer
//! is read within its cap, and only the questions asked are answered.

#![no_main]

use std::collections::BTreeMap;

use herald_core::{Options, Question};
use herald_models::{Asked, Model, Speaks, bedrock};
use libfuzzer_sys::fuzz_target;
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;

fuzz_target!(|bytes: &[u8]| {
    let options = Options::new(BTreeMap::from([
        ("high".to_owned(), "it blocks a release".to_owned()),
        ("low".to_owned(), "it can wait".to_owned()),
    ]))
    .expect("two options");
    let questions = [Question {
        id: "priority",
        instructions: "How urgent is it?",
        options: &options,
    }];
    let state = String::from_utf8_lossy(bytes);
    for speaks in [
        Speaks::TypeSafe,
        Speaks::OpenAi,
        Speaks::Anthropic,
        Speaks::Gemini,
        Speaks::Bedrock,
        Speaks::WorkersAi,
        Speaks::Spin,
    ] {
        let model = Model {
            speaks,
            base: if speaks.bound() {
                String::new()
            } else {
                "https://models.example/v1".to_owned()
            },
            model: "pinned-1".to_owned(),
            key: None,
            header: None,
            format: speaks.format(),
            most: 4_096,
            tokens: 512,
            aws: Some(bedrock::Keys {
                region: "eu-west-1".to_owned(),
                access_key_id: Secret::named("AWS_ACCESS_KEY_ID", "AKIDEXAMPLE"),
                secret_access_key: Secret::named("AWS_SECRET_ACCESS_KEY", "fuzzed"),
                session_token: None,
            }),
            binding: Some("AI".to_owned()),
        };
        let answers = match model.asked(&state, &questions).expect("asked") {
            Asked::Sent(sent) => {
                assert!(sent.request().body.len() > state.len());
                sent.answers(&Response::new(200, Headers::new(), bytes.to_vec()))
            }
            Asked::Bound(bound) => {
                let inference = bound.inference();
                let asked = inference.inputs().map_or_else(
                    || inference.prompt().map(str::len),
                    |inputs| Some(inputs.to_string().len()),
                );
                assert!(asked.is_some_and(|asked| asked > state.len()));
                inference
                    .read(bytes)
                    .map(|answered| bound.answers(&answered))
            }
        };
        if let Ok(answers) = answers {
            assert!(answers.keys().all(|id| id == "priority"));
            assert!(bytes.len() <= 4_096);
        }
    }
});
