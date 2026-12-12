use herald_aws::{Endpoint, REGION, region_refused};
use herald_lunarlight::{Herald, Lunarlight, secret_to_lunarlight};
use herald_ports::{Clock, Http, RecordOptions, Secret, Secrets};
use herald_records::{KvRecords, KvStore};
use lunarlight_store_dynamodb::{DynamoDb, Table, Undrawn};

use crate::options::StoreOptions;

/// The service DynamoDB's requests are signed for.
const SERVICE: &str = "dynamodb";

/// What a DynamoDB store's requests are signed with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credentials {
    /// The access key's id.
    pub access_key_id: Secret,
    /// The secret access key.
    pub secret_access_key: Secret,
    /// A session token, where the credentials are temporary.
    pub session_token: Option<Secret>,
}

/// Where the records are kept: a DynamoDB table in a region, reached with
/// credentials that may read and write its items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dynamodb {
    endpoint: Endpoint,
    region: String,
    table: String,
    credentials: Credentials,
}

impl Dynamodb {
    /// The table `table` in `region`, reached at `endpoint` or the region's
    /// own, with `credentials`.
    #[must_use]
    pub fn new(
        table: &str,
        region: &str,
        endpoint: Option<&str>,
        credentials: Credentials,
    ) -> Self {
        Self {
            endpoint: Endpoint::new(SERVICE, region, endpoint),
            region: region.to_owned(),
            table: table.to_owned(),
            credentials,
        }
    }

    /// The table `options` name, in their region or the platform's, with
    /// the credentials they name read through `secrets`.
    ///
    /// # Errors
    ///
    /// When no region is given or set, or a credential is not set.
    pub async fn reached<S: Secrets>(options: &StoreOptions, secrets: &S) -> Result<Self, String> {
        let region = match &options.region {
            Some(region) => region.clone(),
            None => secrets
                .secret(REGION)
                .await
                .map(|region| region.expose().to_owned())
                .map_err(|_| format!("{REGION} is not set; give the dynamodb store a region"))?,
        };
        if let Some(why) = region_refused(&region) {
            return Err(format!("{REGION} is set, but {why}"));
        }
        let required = |name: &str| {
            let name = name.to_owned();
            async move {
                secrets.secret(&name).await.map_err(|_| {
                    format!("{name} is not set; the dynamodb store signs its requests with it")
                })
            }
        };
        let credentials = Credentials {
            access_key_id: required(options.access_key_id()).await?,
            secret_access_key: required(options.secret_access_key()).await?,
            session_token: secrets.secret(options.session_token()).await.ok(),
        };
        Ok(Self::new(
            options.table(),
            &region,
            options.endpoint.as_deref(),
            credentials,
        ))
    }

    /// The base URL it reaches.
    #[must_use]
    pub fn api(&self) -> &str {
        self.endpoint.url()
    }

    /// The host its requests are signed for: the endpoint's, with its port
    /// where that is not its scheme's.
    #[must_use]
    pub fn host(&self) -> &str {
        self.endpoint.host()
    }

    /// The store kept in the table, reached through `http` and signed at the
    /// time `clock` tells, keeping its records as `options` say, in
    /// Lunarlight's layout: the string partition key `pk`, the string sort
    /// key `sk`, each record's bytes in `value` and its versionstamp in
    /// `stamp`.
    ///
    /// Each versionstamp it writes is `nonce`, a nonce no other run takes,
    /// and a count of the stamps made from it in this process.
    ///
    /// # Errors
    ///
    /// When a credential cannot be held as Lunarlight holds one, or the
    /// endpoint cannot be signed for.
    pub fn store<H: Http, C: Clock>(
        self,
        http: H,
        clock: C,
        nonce: String,
        options: RecordOptions,
    ) -> Result<DynamodbStore<H, C>, String> {
        let held = |secret: &Secret| secret_to_lunarlight(secret).map_err(|why| why.to_string());
        let credentials = lunarlight_store_dynamodb::Credentials {
            access_key_id: held(&self.credentials.access_key_id)?,
            secret_access_key: held(&self.credentials.secret_access_key)?,
            session_token: self
                .credentials
                .session_token
                .as_ref()
                .map(held)
                .transpose()?,
        };
        let table = Table {
            name: self.table,
            region: self.region,
            endpoint: Some(self.endpoint.url().to_owned()),
        };
        let kept = DynamoDb::with_nonce(
            table,
            credentials,
            Lunarlight(http),
            Lunarlight(clock),
            nonce,
        )
        .map_err(|refused| refused.reason().to_owned())?;
        Ok(KvRecords::kept(Herald(kept), None, options))
    }
}

/// The table a [`DynamodbStore`] keeps its records in.
pub type DynamodbTable<H, C> = Herald<DynamoDb<Lunarlight<H>, Lunarlight<C>, Undrawn>>;

/// The store a [`Dynamodb`] table keeps.
pub type DynamodbStore<H, C> = KvStore<DynamodbTable<H, C>>;
