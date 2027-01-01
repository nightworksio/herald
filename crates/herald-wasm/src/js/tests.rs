use herald_compose::{Host as _, KvAt, SqlAt};
use herald_config::{Files as _, Reach, UNCONTAINED, Unread, Within};
use herald_ports::{
    Answered as _, Answering as _, Base, Binding, Outbound, opened_with, out_of_reach, public_half,
    sealed_with, signature, verified,
};
use herald_records::KvRecords;
use herald_testing::{kv_conformance, store_conformance};
use js_sys::{Array, Uint8Array};
use lunarlight_clock::{Clock as _, Timeout, Timer as _};
use lunarlight_crypto::{
    Algorithm, Cipher, CryptoError, NONCE_LENGTH, PrivateKey, PublicKey, Sealing, SharedKey,
    Signer as _, SigningKey, TAG_LENGTH, Verifier as _, VerifyingKey,
};
use lunarlight_crypto::{decode_base64, encode_base64};
use lunarlight_egress::{Outward, Policy};
use lunarlight_http::{Http as _, HttpError, Method, Request, UnansweredKind};
use lunarlight_llm::{Api, Ask, Infer as _, Kind, Limits, Message, Schema};
use lunarlight_rand::Random as _;
use lunarlight_secret::{Secret, SecretError, SecretText, Secrets as _};
use lunarlight_store::{Answer, Dialect, Kv as _, Sql, Statement, Value, Versionstamp};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::wasm_bindgen_test;

use super::bindings::HostObject;
use super::crypto::WorkerCrypto;
use super::herald::{Given, Herald, Hosted};
use super::host::{JsHost, sql_at};
use super::sessions::{JsTaker, JsTimer, socket_policy};
use super::{bytes, member, object, pair_array, pairs, strings, strings_of};

mod connections;
mod stores;

#[wasm_bindgen(inline_js = r#"
export function storage() {
  const exec = (sql, ...values) => {
    let rows = [values];
    if (sql.startsWith("SELECT total_changes()")) rows = [[3, 3]];
    else if (sql.includes("pragma_foreign_key_check")) rows = [];
    return { raw: () => ({ toArray: () => rows }), columnNames: values.map((_, index) => `c${index}`) };
  };
  return { sql: { exec }, transactionSync: (run) => run() };
}
export function host(vars) {
  const kept = new Map();
  let stamp = 0;
  const named = (key) => JSON.stringify(key);
  return {
    vars,
    secret(name) {
      if (name === "LATER") return Promise.resolve("later");
      if (name === "NOW") return "now";
      if (name === "HERALD_CONFORMANCE_SECRET") return "conforms";
      return undefined;
    },
    async fetch(request) {
      if (request.url.includes("down")) throw new Error("down");
      if (request.url.includes("larger")) return { status: 200, headers: [], larger: true };
      const said = `${request.method} ${request.url} ${request.headers.length} ${request.body.length}`;
      return {
        status: 200,
        headers: [["x-public", String(request.public)], ["x-most", String(request.most)]],
        body: new TextEncoder().encode(said),
      };
    },
    async sql(at) {
      if (at.kind === "d1") {
        return {
          prepare(sql) {
            return { bind: (...values) => ({ sql, values }) };
          },
          async batch(statements) {
            return statements.map(({ sql, values }) => {
              if (sql === "SELECT changes() AS changed") {
                return { results: [{ changed: 3 }], meta: { changes: 0, changed_db: false } };
              }
              const read = sql.startsWith("SELECT");
              const row = Object.fromEntries(values.map((value, index) => [`c${index}`, value]));
              if (sql.includes("fraction")) row.fraction = 1.5;
              return { results: read ? [row] : [], meta: { changes: read ? 0 : 3, changed_db: !read } };
            });
          },
        };
      }
      if (at.kind === "postgres") {
        return {
          transaction: async (asked) => asked.map(({ params }, index) => ({
            rows: [[params.map((value) => (value === null ? "null" : typeof value)).join(" "), ...params]],
            changed: index,
          })),
        };
      }
      if (at.kind !== "durable-object") throw new Error(`no ${at.kind} here`);
      if (at.object === "inside") return { storage: storage() };
      const stub = {
        async transaction(asked) {
          return {
            answers: asked.map((statement, index) => ({ names: statement.params.map((_, at) => `c${at}`), rows: [statement.params], changed: index })),
          };
        },
      };
      return {
        namespace: {
          idFromName: (name) => (name === at.object ? name : undefined),
          get: (id) => (id === "herald" ? stub : undefined),
        },
      };
    },
    ai(binding) {
      if (binding !== "AI") throw new Error(`the Worker has no binding ${binding}`);
      return {
        async run(model, inputs) {
          if (model === "down") throw new Error("down");
          if (model === "cyclic") {
            const cyclic = {};
            cyclic.self = cyclic;
            return cyclic;
          }
          return { response: { model, asked: inputs.messages.length } };
        },
      };
    },
    async kv(at) {
      if (at.kind !== "deno-kv") throw new Error(`no ${at.kind} here`);
      const found = (key) => kept.get(named(key));
      return {
        async get(key) {
          const entry = found(key);
          return entry
            ? { key, value: entry.value, versionstamp: entry.stamp }
            : { key, value: null, versionstamp: null };
        },
        atomic() {
          const checks = [];
          const writes = [];
          const atomic = {
            check(check) {
              checks.push(check);
              return atomic;
            },
            set(key, value) {
              writes.push({ key, value });
              return atomic;
            },
            delete(key) {
              writes.push({ key });
              return atomic;
            },
            async commit() {
              if (checks.some((check) => (found(check.key)?.stamp ?? null) !== check.versionstamp)) {
                return { ok: false };
              }
              stamp += 1;
              const versionstamp = String(stamp).padStart(20, "0");
              for (const write of writes) {
                if (write.value === undefined) kept.delete(named(write.key));
                else kept.set(named(write.key), { key: write.key, value: write.value, stamp: versionstamp });
              }
              return { ok: true, versionstamp };
            },
          };
          return atomic;
        },
        list(selector) {
          const entries = [...kept.values()].filter(
            (entry) =>
              entry.key.length > selector.prefix.length &&
              selector.prefix.every((part, index) => entry.key[index] === part),
          );
          let next = 0;
          return {
            async next() {
              if (next === entries.length) return { done: true, value: undefined };
              const entry = entries[next++];
              return { done: false, value: { key: entry.key, value: entry.value, versionstamp: entry.stamp } };
            },
          };
        },
      };
    },
  };
}
"#)]
extern "C" {
    fn host(vars: &JsValue) -> HostObject;
    fn storage() -> JsValue;
}

#[wasm_bindgen(inline_js = r#"
let log;
let lines;
export function hear() {
  lines = [];
  log = console.log;
  console.log = (line) => lines.push(line);
}
export function heard() {
  console.log = log;
  return lines;
}
"#)]
extern "C" {
    fn hear();
    fn heard() -> JsValue;
}

const RSA: &str = include_str!("../../../herald-crypto/fixtures/rsa-2048-pkcs8.test.hex");
const RSA_SPKI: &str = include_str!("../../../herald-crypto/fixtures/rsa-2048-spki.test.pem");
/// RFC 8410's example Ed25519 private key, as PKCS#8, and the public key
/// it publishes.
const ED25519: &str = include_str!("../../fixtures/ed25519-rfc8410-pkcs8.test.hex");
const ED25519_SPKI: &str = "MCowBQYDK2VwAyEAGb9ECWmEzf6FQbrBZ9w7lshQhqowtrbLDFw4rXAxZuE=";

fn unhex(text: &str) -> Vec<u8> {
    lunarlight_crypto::decode_hex(text.trim()).unwrap()
}

fn pem(der: &[u8]) -> String {
    format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        encode_base64(der)
    )
}

fn hosted() -> JsHost {
    JsHost::new(host(&object(&[
        ("GITHUB_REPOSITORY", "cli/cli".into()),
        ("EMPTY", "".into()),
    ])))
}

#[wasm_bindgen_test]
async fn the_host_waits_with_the_event_loop_s_timer() {
    hosted()
        .pauser()
        .unwrap()
        .sleep_boxed(std::time::Duration::from_millis(1))
        .await;
}

#[wasm_bindgen_test]
fn each_nonce_the_host_gives_is_16_hex_digits_and_new() {
    let host = hosted();
    let first = host.nonce();
    assert_eq!(first.len(), 16);
    assert!(first.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_ne!(host.nonce(), first);
}

#[wasm_bindgen_test]
fn the_host_waits_between_sendings_on_its_own_timer() {
    assert!(hosted().timer().is_some());
}

fn crypto() -> WorkerCrypto {
    WorkerCrypto::default()
}

#[wasm_bindgen_test]
async fn an_hmac_is_rfc_4231_s_and_verifies_only_for_its_message() {
    let message = b"what do ya want for nothing?";
    let key = Secret::named("K", "Jefe");
    let mac = signature(&crypto(), Algorithm::HmacSha256, &key, message)
        .await
        .unwrap();
    assert_eq!(
        lunarlight_crypto::encode_hex(&mac),
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );
    assert!(verified(&crypto(), Algorithm::HmacSha256, b"Jefe", message, &mac).await);
    assert!(!verified(&crypto(), Algorithm::HmacSha256, b"Jefe", b"else", &mac).await);
    assert_eq!(
        public_half(&crypto(), Algorithm::HmacSha256, &key).await,
        Err(CryptoError::WrongKey {
            algorithm: Algorithm::HmacSha256,
            name: Some("K".to_owned())
        })
    );
    let shared = SharedKey::from_text(&key).unwrap();
    assert_eq!(
        crypto()
            .verify(
                Algorithm::HmacSha512,
                VerifyingKey::Shared(&shared),
                message,
                &mac
            )
            .await,
        Ok(false)
    );
}

#[wasm_bindgen_test]
async fn an_ed25519_key_publishes_rfc_8410_s_public_key_and_verifies_its_own_signature() {
    let key = Secret::named("ED", pem(&unhex(ED25519)));
    let public = public_half(&crypto(), Algorithm::Ed25519, &key)
        .await
        .unwrap();
    assert_eq!(public, decode_base64(ED25519_SPKI).unwrap());
    let signed = signature(&crypto(), Algorithm::Ed25519, &key, b"note")
        .await
        .unwrap();
    let raw = &public[12..];
    assert!(verified(&crypto(), Algorithm::Ed25519, raw, b"note", &signed).await);
    assert!(!verified(&crypto(), Algorithm::Ed25519, raw, b"other", &signed).await);
    assert!(!verified(&crypto(), Algorithm::Ed25519, b"short", b"note", &signed).await);
    assert_eq!(
        signature(
            &crypto(),
            Algorithm::Ed25519,
            &Secret::named("BAD", "not a key!"),
            b"note"
        )
        .await,
        Err(CryptoError::Unread(
            PrivateKey::from_pem(&Secret::named("BAD", "not a key!")).unwrap_err()
        ))
    );
    let private = PrivateKey::from_pem(&key).unwrap();
    assert_eq!(
        crypto()
            .sign(
                Algorithm::RsaPkcs1Sha256,
                SigningKey::Private(&private),
                b"note"
            )
            .await,
        Err(CryptoError::WrongKey {
            algorithm: Algorithm::RsaPkcs1Sha256,
            name: Some("ED".to_owned())
        })
    );
}

#[wasm_bindgen_test]
async fn a_key_web_crypto_signs_nothing_with_is_refused_and_gives_no_public_half() {
    let fake = herald_testing::rsa_key("FAKE", 4);
    let refused = Err(CryptoError::Refused {
        name: Some("FAKE".to_owned()),
    });
    assert_eq!(
        signature(&crypto(), Algorithm::RsaPkcs1Sha256, &fake, b"note").await,
        refused
    );
    assert_eq!(
        public_half(&crypto(), Algorithm::RsaPkcs1Sha256, &fake).await,
        refused
    );
}

#[wasm_bindgen_test]
async fn a_sealed_value_opens_only_under_its_key_purpose_and_bound_data_as_ring_opens_it() {
    let key = Secret::named("APP", "the App's key");
    let token = Sealing::new("token", b"bound");
    let opened = |sealing, sealed: Vec<u8>| {
        let key = key.clone();
        async move {
            opened_with(&crypto(), &key, sealing, &sealed)
                .await
                .map(|opened| opened.expose().clone())
        }
    };
    let sealed = sealed_with(&crypto(), &key, token, b"ghs_minted")
        .await
        .unwrap();
    assert_eq!(sealed.len(), NONCE_LENGTH + 10 + TAG_LENGTH);
    assert_eq!(
        opened(token, sealed.clone()).await,
        Ok(b"ghs_minted".to_vec())
    );
    let refused = Err(CryptoError::Unsealed {
        name: Some("APP".to_owned()),
    });
    let other = Sealing::new("other", b"bound");
    let moved = Sealing::new("token", b"other");
    assert_eq!(opened(other, sealed.clone()).await, refused);
    assert_eq!(opened(moved, sealed.clone()).await, refused);
    assert_eq!(opened(token, sealed[..8].to_vec()).await, refused);
    assert_eq!(
        opened(
            token,
            unhex("000102030405060708090a0b47ec349fd84f0dda1c482d086372fa4ec7df8ddeac7f830d93c1")
        )
        .await,
        Ok(b"ghs_minted".to_vec())
    );
    let chacha = token.with_cipher(Cipher::ChaCha20Poly1305);
    let sealed_chacha = sealed_with(&crypto(), &key, chacha, b"ghs_minted")
        .await
        .unwrap();
    assert_eq!(
        opened(chacha, sealed_chacha).await,
        Ok(b"ghs_minted".to_vec())
    );
    assert_eq!(opened(chacha, sealed).await, refused);
}

#[wasm_bindgen_test]
fn the_host_draws_as_many_random_bytes_as_asked_and_each_draw_anew() {
    let first = crypto().bytes(32).unwrap();
    assert_eq!(first.len(), 32);
    assert_ne!(crypto().bytes(32).unwrap(), first);
}

#[wasm_bindgen_test]
async fn an_rsa_key_publishes_its_spki_and_verifies_through_its_pkcs1() {
    let key = Secret::named("RSA", pem(&unhex(RSA)));
    let public = public_half(&crypto(), Algorithm::RsaPkcs1Sha256, &key)
        .await
        .unwrap();
    assert_eq!(public, PublicKey::from_pem(RSA_SPKI).unwrap().to_spki());
    let signed = signature(
        &crypto(),
        Algorithm::RsaPkcs1Sha256,
        &key,
        b"(request-target): post /inbox",
    )
    .await
    .unwrap();
    let pkcs1 = &public[24..];
    assert!(
        verified(
            &crypto(),
            Algorithm::RsaPkcs1Sha256,
            pkcs1,
            b"(request-target): post /inbox",
            &signed
        )
        .await
    );
}

#[wasm_bindgen_test]
async fn the_host_gives_its_variables_secrets_and_time() {
    let hosted = hosted();
    assert_eq!(hosted.var("GITHUB_REPOSITORY").as_deref(), Some("cli/cli"));
    assert_eq!(hosted.var("EMPTY").as_deref(), None);
    assert_eq!(hosted.var("UNSET").as_deref(), None);
    let secrets = hosted.secrets();
    assert_eq!(secrets.get("NOW").await.unwrap().expose(), "now");
    assert_eq!(secrets.get("LATER").await.unwrap().expose(), "later");
    assert_eq!(
        secrets.get("UNSET").await,
        Err(SecretError::Missing {
            name: "UNSET".to_owned()
        })
    );
    assert!(hosted.clock().now().as_second() > 1_700_000_000);
}

#[wasm_bindgen_test]
async fn a_connection_fetches_through_the_host_only_what_it_may_reach() {
    let hosted = hosted();
    let http = hosted
        .connect(Base::At("https://api.example/v1"), &Outbound::default())
        .unwrap();
    let request = Request::new(Method::Post, SecretText::plain("https://api.example/v1/x"))
        .header("Accept", SecretText::plain("*/*"))
        .body(b"hi".to_vec());
    let response = http.send(request).await.unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(response.whole(), b"POST https://api.example/v1/x 1 2");
    assert_eq!(
        response
            .headers
            .get("x-public")
            .map(|value| value.expose().to_string()),
        Some("false".to_owned())
    );
    let other = SecretText::plain("https://other.example/");
    assert_eq!(
        http.send(Request::new(Method::Get, other.clone())).await,
        Err(out_of_reach(&other))
    );
    let down = SecretText::plain("https://api.example/down");
    assert_eq!(
        http.send(Request::new(Method::Get, down.clone())).await,
        Err(HttpError::new(UnansweredKind::Broken, &down, "down"))
    );
    let small = Request::new(Method::Get, SecretText::plain("https://api.example/v1")).at_most(3);
    assert_eq!(
        http.answer(small).await,
        Err(herald_ports::Unread::Larger {
            most: 3,
            status: 200
        })
    );
    let larger =
        Request::new(Method::Get, SecretText::plain("https://api.example/larger")).at_most(9);
    assert_eq!(
        http.answer(larger).await,
        Err(herald_ports::Unread::Larger {
            most: 9,
            status: 200
        })
    );
    let public = hosted.connect(Base::Public, &Outbound::default()).unwrap();
    let fetched = public
        .send(Request::new(
            Method::Get,
            SecretText::plain("https://social.example/users/ana"),
        ))
        .await
        .unwrap();
    assert_eq!(
        fetched
            .headers
            .get("x-public")
            .map(|value| value.expose().to_string()),
        Some("true".to_owned())
    );
    assert!(
        hosted
            .connect(Base::At("http://api.example"), &Outbound::default())
            .is_err()
    );
}

#[wasm_bindgen_test]
async fn a_binding_the_host_has_runs_its_models_and_one_it_lacks_is_refused() {
    let hosted = hosted();
    let ai = hosted.inference(Binding::WorkersAi("AI")).unwrap();
    let schema = Schema::new(serde_json::json!({
        "type": "object",
        "properties": { "model": { "type": "string" }, "asked": { "type": "integer" } },
        "required": ["model", "asked"],
        "additionalProperties": false
    }))
    .unwrap();
    let asked = |model: &str, most| {
        Api::workers_ai()
            .limits(Limits::new().answer(most))
            .infer(
                &Ask::new(model, schema.clone(), 8)
                    .system("told")
                    .message(Message::user("asked")),
            )
            .unwrap()
    };
    for most in [100, 36] {
        assert_eq!(
            ai.infer(&asked("m", most))
                .await
                .map(|answer| answer.value().clone()),
            Ok(serde_json::json!({ "model": "m", "asked": 2 }))
        );
    }
    assert_eq!(
        ai.infer(&asked("m", 35)).await.unwrap_err().reason(),
        Kind::TooLong
    );
    for failing in [asked("down", 100), asked("cyclic", 100)] {
        assert_eq!(
            ai.infer(&failing).await.unwrap_err().reason(),
            Kind::ServerError
        );
    }
    assert_eq!(
        ai.infer(
            &Api::spin()
                .infer(&Ask::new("m", schema.clone(), 8).message(Message::user("asked")))
                .unwrap()
        )
        .await
        .unwrap_err()
        .reason(),
        Kind::Unsupported
    );
    assert_eq!(
        hosted
            .inference(Binding::WorkersAi("NONE"))
            .err()
            .as_deref(),
        Some("the Worker has no binding NONE")
    );
    assert!(hosted.inference(Binding::SpinLlm).is_err());
}

#[wasm_bindgen_test]
async fn the_host_passes_the_host_suite() {
    use herald_compose::{CONFORMANCE_EMPTY, CONFORMANCE_VAR, CONFORMS, host_conformance};

    let hosted = JsHost::new(host(&object(&[
        (CONFORMANCE_VAR, CONFORMS.into()),
        (CONFORMANCE_EMPTY, "".into()),
    ])));
    assert_eq!(host_conformance(&hosted).await, Ok(()));
}

#[wasm_bindgen_test]
fn an_answer_s_headers_are_written_as_the_pairs_a_request_s_are_read_by() {
    let headers = vec![
        ("etag".to_owned(), "\"1.0.20\"".to_owned()),
        ("signature".to_owned(), "herald=:AA==:".to_owned()),
    ];
    let written = pair_array(&headers);
    assert_eq!(written.length(), 2);
    assert_eq!(pairs(&written.into()), headers);
}

#[wasm_bindgen_test]
async fn a_composed_herald_answers_polls_and_keeps_house() {
    let composed = Herald::compose(
        host(&object(&[])),
        "version = 1\n[store]\nkind = \"deno-kv\"\n".to_owned(),
        JsValue::UNDEFINED,
        "deno".to_owned(),
    )
    .await
    .unwrap_or_else(|_| panic!("composed"));
    let request = object(&[
        ("method", "GET".into()),
        ("path", "/healthz".into()),
        ("headers", Array::new().into()),
        ("body", Uint8Array::new_with_length(0).into()),
    ]);
    let answered = JsFuture::from(composed.answer(request, false))
        .await
        .unwrap();
    assert_eq!(member(&answered, "status").as_f64(), Some(200.0));
    assert_eq!(bytes(&member(&answered, "body")), b"herald is up");
    assert!(member(&answered, "work").is_undefined());
    let polled = JsFuture::from(composed.poll()).await.unwrap();
    assert_eq!(strings_of(&polled), Vec::<String>::new());
    let kept = JsFuture::from(composed.housekeep()).await.unwrap();
    assert_eq!(strings_of(&kept), Vec::<String>::new());
    assert_eq!(strings(&["a"]).length(), 1);
    let schedule = composed.schedule();
    assert!(member(&schedule, "poll").is_undefined());
    assert!(super::herald::public("1.1.1.1"));
    assert!(!super::herald::public("10.0.0.1"));
    assert_eq!(bytes(&JsValue::NULL), Vec::<u8>::new());
    assert_eq!(bytes(&JsValue::UNDEFINED), Vec::<u8>::new());
    let scheduled = Herald::compose(
        host(&object(&[])),
        "version = 1\n[store]\nkind = \"deno-kv\"\n[schedule]\npoll = \"1m\"\n".to_owned(),
        JsValue::UNDEFINED,
        "deno".to_owned(),
    )
    .await
    .unwrap_or_else(|_| panic!("composed"));
    assert_eq!(
        member(&scheduled.schedule(), "poll").as_f64(),
        Some(60_000.0)
    );
}

#[wasm_bindgen_test]
async fn a_host_listens_where_it_is_told_and_otherwise_where_the_config_or_the_variable_it_reads_says()
 {
    let composed = Herald::compose(
        host(&object(&[])),
        "version = 1\n[store]\nkind = \"deno-kv\"\n[server]\nlisten = \"[::1]:9000\"\n".to_owned(),
        JsValue::UNDEFINED,
        "deno".to_owned(),
    )
    .await
    .unwrap_or_else(|_| panic!("composed"));
    let configured = composed.listen(None).unwrap_or_else(|_| panic!("listens"));
    assert_eq!(
        member(&configured, "hostname").as_string().as_deref(),
        Some("::1")
    );
    assert_eq!(member(&configured, "port").as_f64(), Some(9000.0));
    let told = composed
        .listen(Some("0.0.0.0:8081".to_owned()))
        .unwrap_or_else(|_| panic!("listens"));
    assert_eq!(
        member(&told, "hostname").as_string().as_deref(),
        Some("0.0.0.0")
    );
    assert_eq!(member(&told, "port").as_f64(), Some(8081.0));
    assert!(composed.listen(Some("herald:8080".to_owned())).is_err());
    let read = Herald::compose(
        host(&object(&[("LISTEN", "[::1]:9001".into())])),
        "version = 1\n[store]\nkind = \"deno-kv\"\n[server]\nlisten = { env = \"LISTEN\" }\n"
            .to_owned(),
        JsValue::UNDEFINED,
        "deno".to_owned(),
    )
    .await
    .unwrap_or_else(|_| panic!("composed"));
    let variable = read.listen(None).unwrap_or_else(|_| panic!("listens"));
    assert_eq!(member(&variable, "port").as_f64(), Some(9001.0));
}

#[wasm_bindgen_test]
async fn a_host_keeps_the_limits_server_sets() {
    use herald_config::Server;

    let composed = Herald::compose(
        host(&object(&[])),
        "version = 1\n[store]\nkind = \"deno-kv\"\n[server]\nconnections = 3\nbody = \"64KiB\"\n"
            .to_owned(),
        JsValue::UNDEFINED,
        "deno".to_owned(),
    )
    .await
    .unwrap_or_else(|_| panic!("composed"));
    let limits = composed.limits();
    assert_eq!(member(&limits, "body").as_f64(), Some(65_536.0));
    assert_eq!(member(&limits, "connections").as_f64(), Some(3.0));
    assert_eq!(
        member(&limits, "read").as_f64(),
        crate::numbers::millis(Server::READ)
    );
    assert_eq!(
        member(&limits, "held").as_f64(),
        crate::numbers::millis(Server::HELD)
    );
}

#[wasm_bindgen_test]
async fn a_config_with_mistakes_or_an_unkept_store_is_not_composed() {
    let mistaken = Herald::compose(
        host(&object(&[])),
        "version = 1\n[store]\nkind = \"nowhere\"\n".to_owned(),
        JsValue::UNDEFINED,
        "deno".to_owned(),
    )
    .await;
    assert!(mistaken.is_err());
    let unkept = Herald::compose(
        host(&object(&[])),
        "version = 1\n[store]\nkind = \"sqlite\"\n".to_owned(),
        JsValue::UNDEFINED,
        "deno".to_owned(),
    )
    .await;
    assert!(unkept.is_err());
    let nowhere = Herald::compose(
        host(&object(&[])),
        "version = 1\n[store]\nkind = \"markers\"\n".to_owned(),
        JsValue::UNDEFINED,
        "elsewhere".to_owned(),
    )
    .await;
    assert!(nowhere.is_err());
}

#[wasm_bindgen_test]
async fn work_is_taken_up_to_the_most_at_once_and_done_on_the_event_loop() {
    use herald_flows::Taker as _;

    JsTimer.sleep(std::time::Duration::from_millis(1)).await;
    let composed = Herald::compose(
        host(&object(&[])),
        "version = 1\n[store]\nkind = \"markers\"\n[server]\njobs = 1\n".to_owned(),
        JsValue::UNDEFINED,
        "worker".to_owned(),
    )
    .await
    .unwrap_or_else(|_| panic!("composed"));
    let taker = JsTaker {
        composed: composed.composed(),
    };
    let place = taker.place().expect("a place in an empty room");
    assert!(taker.place().is_none());
    let destination = herald_core::DestinationName::new("chat");
    taker.fill(
        place,
        herald_flows::Job::Interact {
            destination: destination.clone(),
            asked: Vec::new(),
        },
    );
    assert!(taker.place().is_none());
    hear();
    taker.report(&destination, "heard".to_owned());
    let said = heard();
    assert_eq!(strings_of(&said), ["chat: heard"]);
    JsTimer.sleep(std::time::Duration::from_millis(5)).await;
    assert!(taker.place().is_some());
    let connect = js_sys::Function::new_no_args("throw new Error('no stream here')");
    let held = JsFuture::from(composed.hold(connect)).await.unwrap();
    assert!(held.is_undefined());
}

#[wasm_bindgen(inline_js = r#"
export function reader() {
  return (name, within) => {
    if (name === "out.md") return null;
    if (name !== "post.md") return undefined;
    return within === undefined ? "beside" : `in ${within}`;
  };
}
export function given() {
  return { "post.md": "listed" };
}
export function bounded(allowed) {
  const read = () => undefined;
  read.allowed = allowed;
  read.beside = "/srv/config";
  read.resolved = (directory) => (directory === "/srv/link" ? "/etc" : directory);
  return read;
}
export function besideOnly() {
  const read = () => undefined;
  read.beside = "/srv/config";
  return read;
}
"#)]
extern "C" {
    fn reader() -> JsValue;
    fn given() -> JsValue;
    fn bounded(allowed: JsValue) -> JsValue;
    #[wasm_bindgen(js_name = besideOnly)]
    fn beside_only() -> JsValue;
}

#[wasm_bindgen_test]
fn a_reader_s_host_names_what_files_allowed_may_reach_every_link_followed() {
    let listed = bounded(strings(&["/srv/herald"]).into());
    let files = Given(&listed);
    assert_eq!(files.reach(), Reach::Listed(vec!["/srv/herald".to_owned()]));
    assert_eq!(files.resolved("/srv/link"), Some("/etc".to_owned()));
    assert_eq!(
        files.resolved("/srv/herald"),
        Some("/srv/herald".to_owned())
    );
    let beside = beside_only();
    let files = Given(&beside);
    assert_eq!(files.reach(), Reach::Beside("/srv/config".to_owned()));
    assert_eq!(files.resolved("/srv/config"), None);
    let plain = reader();
    assert_eq!(Given(&plain).reach(), Reach::Named);
    let given = given();
    assert_eq!(Given(&given).reach(), Reach::Named);
    assert_eq!(Given(&given).resolved("/srv"), None);
}

#[wasm_bindgen_test]
fn a_reader_is_asked_for_each_file_within_its_directory_and_null_is_a_file_outside_it() {
    let reader = reader();
    let files = Given(&reader);
    assert_eq!(
        files.read("post.md", Within::Beside),
        Ok("beside".to_owned())
    );
    assert_eq!(
        files.read("post.md", Within::Allowed("/etc/herald")),
        Ok("in /etc/herald".to_owned())
    );
    assert_eq!(files.read("out.md", Within::Beside), Err(Unread::Outside));
    assert_eq!(
        files.read("absent.md", Within::Beside),
        Err(Unread::Failed(
            "absent.md is not among the files herald was given".to_owned()
        ))
    );
    assert_eq!(files.read_inside("post.md"), Err(UNCONTAINED.to_owned()));
}

#[wasm_bindgen_test]
fn an_object_of_files_gives_each_by_name() {
    let given = given();
    let files = Given(&given);
    assert_eq!(
        files.read("post.md", Within::Beside),
        Ok("listed".to_owned())
    );
    assert!(matches!(
        files.read("absent.md", Within::Beside),
        Err(Unread::Failed(_))
    ));
}

#[wasm_bindgen_test]
fn the_files_a_host_gives_a_config_are_read_and_resolved_by_their_reader() {
    let host = hosted();
    let reader = reader();
    let files = Hosted {
        files: Given(&reader),
        host: &host,
    };
    assert_eq!(
        files.read("post.md", Within::Beside),
        Ok("beside".to_owned())
    );
    assert_eq!(files.read_inside("post.md"), Err(UNCONTAINED.to_owned()));
    let listed = bounded(strings(&["/srv/herald"]).into());
    let files = Hosted {
        files: Given(&listed),
        host: &host,
    };
    assert_eq!(files.resolved("/srv/link"), Some("/etc".to_owned()));
}

#[wasm_bindgen_test]
fn a_session_s_connection_opens_within_its_silence_anywhere_its_reach_admits() {
    let silence = std::time::Duration::from_secs(7);
    let held = socket_policy(silence);
    assert_eq!(held.connect, Timeout::new(silence).unwrap());
    assert_ne!(held.connect, Policy::STANDARD.connect);
    assert_eq!(held.outward, Outward::InternalAllowed);
    assert_eq!(
        Policy {
            connect: Policy::STANDARD.connect,
            outward: Policy::STANDARD.outward,
            ..held
        },
        Policy::STANDARD
    );
    assert_eq!(
        socket_policy(std::time::Duration::ZERO).connect,
        Policy::STANDARD.connect
    );
}
