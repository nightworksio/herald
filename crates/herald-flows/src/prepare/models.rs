//! The models a run's tasks may ask, each with its key read (ADR-0057,
//! ADR-0059).

use herald_config::{Config, Uses};
use herald_models::{Model, bedrock};
use lunarlight_secret::{Secret, Secrets};

use super::{PrepareError, ReadSecrets};

/// A model a task may ask, its key read, and whether it may be given a
/// private repository's data (ADR-0057).
#[derive(Debug, Clone)]
pub struct PreparedModel {
    pub(crate) name: String,
    pub(crate) model: Model,
    pub(crate) private: bool,
}

/// Why the model `name` cannot be asked with `key`, read from the secret
/// `secret`: a key no header carries as it is, as
/// `lunarlight_http::Credential` checks one.
pub(crate) fn unsendable(name: &str, secret: &str, key: &Secret<String>) -> Option<PrepareError> {
    lunarlight_http::Credential::refusal(key.expose()).map(|_| PrepareError::Unsendable {
        model: name.to_owned(),
        secret: secret.to_owned(),
    })
}

/// Each model of `config` a run that `uses` it asks, its key or the access
/// key a request to Amazon Bedrock is signed with read from `read`, and a
/// session token from `secrets` where it is set (ADR-0057, ADR-0059).
pub(super) async fn prepared_models<S: Secrets>(
    config: &Config,
    (read, secrets): (&ReadSecrets, &S),
    uses: Uses,
) -> Result<Vec<PreparedModel>, PrepareError> {
    let mut models = Vec::new();
    for (name, model) in config.models.iter().filter(|_| uses.asks()) {
        let key = herald_kinds::optional(read, model.key.as_ref()).await?;
        if let Some(unsendable) = model
            .key
            .as_ref()
            .zip(key.as_ref())
            .and_then(|(reference, key)| unsendable(name, &reference.secret, key))
        {
            return Err(unsendable);
        }
        let aws = match (&model.bedrock, &key) {
            (Some(reached), None) => Some(bedrock::Keys {
                region: reached.region.clone(),
                access_key_id: read.get(&reached.access_key_id.secret).await?,
                secret_access_key: read.get(&reached.secret_access_key.secret).await?,
                session_token: secrets.get(&reached.session_token.secret).await.ok(),
            }),
            _ => None,
        };
        models.push(PreparedModel {
            name: name.clone(),
            model: Model {
                speaks: model.speaks,
                base: model.base.clone(),
                model: model.model.clone(),
                key,
                header: model.header.clone(),
                format: model.format,
                most: model.most,
                tokens: model.tokens,
                aws,
                binding: model.binding.clone(),
            },
            private: model.private,
        });
    }
    Ok(models)
}
