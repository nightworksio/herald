use std::net::{IpAddr, Ipv4Addr};
use std::sync::Mutex;

use super::*;

fn token() -> Secret {
    Secret::new("TOKEN", "hunter2")
}

fn lunarlights_token() -> lunarlight_secret::Secret<String> {
    lunarlight_secret::Secret::named("TOKEN", "hunter2")
}

fn expiring() -> Secret {
    Secret::expiring(
        "MINTED",
        "ghs_1",
        Timestamp::from_second(1_800_000_000).unwrap(),
    )
}

fn unnamed() -> lunarlight_secret::Secret<String> {
    lunarlight_secret::Secret::new("hunter2")
}

#[test]
fn a_named_secret_crosses_either_way_whole() {
    assert_eq!(secret_to_lunarlight(&token()), Ok(lunarlights_token()));
    assert_eq!(secret_to_herald(&lunarlights_token()), Ok(token()));
    let crossed = secret_to_herald(&lunarlights_token()).unwrap();
    assert_eq!(crossed.expires(), None);
    assert_eq!(crossed.expose(), "hunter2");
}

#[test]
fn an_expiring_secret_or_an_unnamed_one_does_not_cross() {
    assert_eq!(
        secret_to_lunarlight(&expiring()),
        Err(Unbridged::Expiring {
            name: "MINTED".to_owned()
        })
    );
    assert_eq!(secret_to_herald(&unnamed()), Err(Unbridged::Unnamed));
}

fn texts() -> (SecretText, lunarlight_secret::SecretText) {
    (
        SecretText::plain("Bot ").then_secret(token()).then("!"),
        lunarlight_secret::SecretText::plain("Bot ")
            .and_secret(lunarlights_token())
            .and("!"),
    )
}

#[test]
fn a_text_crosses_either_way_segment_by_segment() {
    let (heralds, lunarlights) = texts();
    assert_eq!(text_to_lunarlight(&heralds), lunarlights.clone());
    assert_eq!(text_to_herald(&lunarlights), Ok(heralds));
    assert_eq!(
        text_to_lunarlight(&SecretText::default()),
        lunarlight_secret::SecretText::default()
    );
}

#[test]
fn a_text_s_expiring_secret_crosses_without_its_expiry_and_an_unnamed_one_does_not_cross() {
    assert_eq!(
        text_to_lunarlight(&SecretText::plain("Bearer ").then_secret(expiring())),
        lunarlight_secret::SecretText::plain("Bearer ")
            .and_secret(lunarlight_secret::Secret::named("MINTED", "ghs_1"))
    );
    assert_eq!(
        text_to_herald(&lunarlight_secret::SecretText::plain("Bearer ").and_secret(unnamed())),
        Err(Unbridged::Unnamed)
    );
}

const METHODS: [(Method, lunarlight_http::Method); 5] = [
    (Method::Get, lunarlight_http::Method::Get),
    (Method::Post, lunarlight_http::Method::Post),
    (Method::Put, lunarlight_http::Method::Put),
    (Method::Patch, lunarlight_http::Method::Patch),
    (Method::Delete, lunarlight_http::Method::Delete),
];

#[test]
fn each_method_herald_sends_crosses_either_way_and_a_head_does_not() {
    for (heralds, lunarlights) in METHODS {
        assert_eq!(method_to_lunarlight(heralds), lunarlights);
        assert_eq!(method_to_herald(lunarlights), Ok(heralds));
    }
    assert_eq!(
        method_to_herald(lunarlight_http::Method::Head),
        Err(Unbridged::Head)
    );
}

fn requests() -> (Request, lunarlight_http::Request) {
    let (heralds, lunarlights) = texts();
    (
        Request::new(Method::Post, SecretText::plain("https://example.org/a"))
            .header("Authorization", heralds)
            .header("Accept", SecretText::plain("application/json"))
            .sealed_body("sealed")
            .at_most(10)
            .repeatable(),
        lunarlight_http::Request::new(
            lunarlight_http::Method::Post,
            lunarlight_secret::SecretText::plain("https://example.org/a"),
        )
        .header("Authorization", lunarlights)
        .header(
            "Accept",
            lunarlight_secret::SecretText::plain("application/json"),
        )
        .sealed_body("sealed")
        .at_most(10)
        .repeatable(),
    )
}

#[test]
fn a_request_crosses_either_way_whole() {
    let (heralds, lunarlights) = requests();
    assert_eq!(request_to_lunarlight(heralds.clone()), lunarlights.clone());
    assert_eq!(request_to_herald(lunarlights), Ok(heralds));
    let plain = Request::new(Method::Get, SecretText::plain("https://example.org"));
    assert_eq!(
        request_to_herald(request_to_lunarlight(plain.clone())),
        Ok(plain)
    );
}

#[test]
fn a_request_s_expiring_secret_crosses_to_lunarlight_without_its_expiry_and_back_plain() {
    let minted = || SecretText::plain("Bearer ").then_secret(expiring());
    let lunarlights = || {
        lunarlight_secret::SecretText::plain("Bearer ")
            .and_secret(lunarlight_secret::Secret::named("MINTED", "ghs_1"))
    };
    let heralds = Request::new(Method::Get, SecretText::plain("https://example.org/a"));
    let headed = request_to_lunarlight(heralds.clone().header("Authorization", minted()));
    assert_eq!(headed.headers.get("Authorization"), Some(&lunarlights()));
    let addressed = request_to_lunarlight(Request {
        url: minted(),
        ..heralds
    });
    assert_eq!(addressed.url, lunarlights());
    let back = request_to_herald(addressed).unwrap();
    let crossed = back
        .url
        .segments()
        .iter()
        .find_map(|segment| match segment {
            Segment::Secret(secret) => Some(secret.clone()),
            Segment::Plain(_) => None,
        });
    assert_eq!(crossed.as_ref().map(Secret::expires), Some(None));
    assert_eq!(crossed, Some(expiring()));
}

#[test]
fn a_request_herald_cannot_hold_does_not_cross_to_herald() {
    let (_, lunarlights) = requests();
    let addressed = lunarlight_http::Request {
        addresses: Some(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]),
        ..lunarlights.clone()
    };
    assert_eq!(request_to_herald(addressed), Err(Unbridged::Addressed));
    let unaddressable = lunarlight_http::Request {
        addresses: Some(Vec::new()),
        ..lunarlights.clone()
    };
    assert_eq!(request_to_herald(unaddressable), Err(Unbridged::Addressed));
    let head = lunarlight_http::Request {
        method: lunarlight_http::Method::Head,
        ..lunarlights.clone()
    };
    assert_eq!(request_to_herald(head), Err(Unbridged::Head));
    let unnamed_url = lunarlight_http::Request {
        url: lunarlight_secret::SecretText::secret(unnamed()),
        ..lunarlights.clone()
    };
    assert_eq!(request_to_herald(unnamed_url), Err(Unbridged::Unnamed));
    let unnamed_header = lunarlights.header(
        "Authorization",
        lunarlight_secret::SecretText::secret(unnamed()),
    );
    assert_eq!(request_to_herald(unnamed_header), Err(Unbridged::Unnamed));
}

#[test]
fn a_response_crosses_to_lunarlight_whole_its_headers_as_received() {
    let response = Response {
        status: 201,
        headers: vec![
            ("Content-Type".to_owned(), "application/json".to_owned()),
            ("Set-Cookie".to_owned(), "session=s3cret".to_owned()),
            ("set-cookie".to_owned(), "theme=dark".to_owned()),
        ],
        body: b"{}".to_vec(),
    };
    let crossed = response_to_lunarlight(response.clone());
    assert_eq!(crossed.status, 201);
    let exposed: Vec<(String, String)> = crossed
        .headers
        .iter()
        .map(|(name, value)| (name.clone(), value.expose().as_str().to_owned()))
        .collect();
    assert_eq!(exposed, response.headers);
    assert_eq!(
        crossed.headers.to_string(),
        "Content-Type: application/json\nSet-Cookie: [REDACTED]\nset-cookie: [REDACTED]"
    );
    assert_eq!(crossed.body, Some(b"{}".to_vec()));
}

#[test]
fn a_stored_value_crosses_either_way_whole() {
    let heralds = Stamped {
        value: b"value".to_vec(),
        versionstamp: Versionstamp("v1".to_owned()),
    };
    let lunarlights = lunarlight_store::Stamped {
        value: b"value".to_vec(),
        versionstamp: lunarlight_store::Versionstamp("v1".to_owned()),
    };
    assert_eq!(stamped_to_lunarlight(heralds.clone()), lunarlights);
    assert_eq!(stamped_to_herald(lunarlights), heralds);
    assert_eq!(
        versionstamp_to_lunarlight(Versionstamp("v2".to_owned())),
        lunarlight_store::Versionstamp("v2".to_owned())
    );
    assert_eq!(
        versionstamp_to_herald(lunarlight_store::Versionstamp("v2".to_owned())),
        Versionstamp("v2".to_owned())
    );
}

#[test]
fn a_pair_crosses_either_way_whole() {
    let key = vec!["herald".to_owned(), "a".to_owned()];
    let heralds = Pair {
        key: key.clone(),
        value: b"value".to_vec(),
    };
    let lunarlights = lunarlight_store::Pair {
        key,
        value: b"value".to_vec(),
    };
    assert_eq!(pair_to_lunarlight(heralds.clone()), lunarlights);
    assert_eq!(pair_to_herald(lunarlights), heralds);
}

fn values() -> [(Value, lunarlight_store::Value); 3] {
    [
        (Value::Null, lunarlight_store::Value::Null),
        (Value::Integer(-7), lunarlight_store::Value::Integer(-7)),
        (
            Value::Text("text".to_owned()),
            lunarlight_store::Value::Text("text".to_owned()),
        ),
    ]
}

#[test]
fn each_value_herald_holds_crosses_either_way_and_bytes_do_not() {
    for (heralds, lunarlights) in values() {
        assert_eq!(value_to_lunarlight(heralds.clone()), lunarlights);
        assert_eq!(value_to_herald(lunarlights), Ok(heralds));
    }
    assert_eq!(
        value_to_herald(lunarlight_store::Value::Bytes(b"b".to_vec())),
        Err(Unbridged::Bytes)
    );
}

#[test]
fn what_a_statement_answers_with_crosses_either_way() {
    for (heralds, lunarlights) in [
        (Answers::Rows, lunarlight_store::Answers::Rows),
        (Answers::Changes, lunarlight_store::Answers::Changes),
    ] {
        assert_eq!(answers_to_lunarlight(heralds), lunarlights);
        assert_eq!(answers_to_herald(lunarlights), heralds);
    }
}

#[test]
fn a_statement_crosses_either_way_its_sql_as_it_is() {
    let sql = "SELECT a FROM t WHERE b = ?1; SELECT c FROM t";
    let (heralds, lunarlights): (Vec<Value>, Vec<lunarlight_store::Value>) =
        values().into_iter().unzip();
    let herald_statement = Statement::change(sql, heralds);
    let lunarlight_statement = lunarlight_store::Statement::change(sql, lunarlights);
    assert_eq!(
        statement_to_lunarlight(herald_statement.clone()),
        lunarlight_statement
    );
    assert_eq!(
        statement_to_herald(lunarlight_statement),
        Ok(herald_statement)
    );
    let bound = lunarlight_store::Statement::query(
        sql,
        vec![lunarlight_store::Value::Bytes(b"b".to_vec())],
    );
    assert_eq!(statement_to_herald(bound), Err(Unbridged::Bytes));
}

#[test]
fn an_answer_crosses_either_way_whole() {
    let (heralds, lunarlights): (Vec<Value>, Vec<lunarlight_store::Value>) =
        values().into_iter().unzip();
    let changed = Changed {
        rows: vec![heralds.clone(), heralds],
        changed: 3,
    };
    let answer = lunarlight_store::Answer {
        rows: vec![lunarlights.clone(), lunarlights],
        changed: 3,
    };
    assert_eq!(changed_to_lunarlight(changed.clone()), answer);
    assert_eq!(answer_to_herald(answer), Ok(changed));
    let bytes = lunarlight_store::Answer::rows(vec![
        vec![lunarlight_store::Value::Null],
        vec![lunarlight_store::Value::Bytes(b"b".to_vec())],
    ]);
    assert_eq!(answer_to_herald(bytes), Err(Unbridged::Bytes));
}

#[test]
fn how_parameters_are_named_crosses_either_way_as_the_dialect_that_names_them_so() {
    for (heralds, lunarlights) in [
        (Parameters::Question, lunarlight_store::Dialect::Sqlite),
        (Parameters::Dollar, lunarlight_store::Dialect::Postgres),
    ] {
        assert_eq!(parameters_to_lunarlight(heralds), lunarlights);
        assert_eq!(dialect_to_herald(lunarlights), heralds);
        for place in [1_u8, 12] {
            assert_eq!(heralds.at(place), lunarlights.at(usize::from(place)));
        }
    }
}

#[test]
fn each_algorithm_herald_names_crosses_either_way_and_no_other_does() {
    let named = [
        (
            Algorithm::HmacSha256,
            lunarlight_crypto::Algorithm::HmacSha256,
        ),
        (Algorithm::Ed25519, lunarlight_crypto::Algorithm::Ed25519),
        (
            Algorithm::RsaSha256,
            lunarlight_crypto::Algorithm::RsaPkcs1Sha256,
        ),
    ];
    for (heralds, lunarlights) in named {
        assert_eq!(algorithm_to_lunarlight(heralds), lunarlights);
        assert_eq!(algorithm_to_herald(lunarlights), Ok(heralds));
    }
    let others = lunarlight_crypto::Algorithm::ALL
        .into_iter()
        .filter(|algorithm| named.iter().all(|(_, known)| known != algorithm));
    assert_eq!(others.clone().count(), 15);
    for other in others {
        assert_eq!(
            algorithm_to_herald(other),
            Err(Unbridged::Algorithm),
            "{other}"
        );
    }
}

#[test]
fn a_sealing_crosses_either_way_whole() {
    let heralds = Sealing {
        purpose: "token",
        bound: b"record",
    };
    let lunarlights = lunarlight_crypto::Sealing::new("token", b"record");
    assert_eq!(sealing_to_lunarlight(heralds), lunarlights);
    assert_eq!(sealing_to_herald(lunarlights), Ok(heralds));
    assert_eq!(
        sealing_to_herald(lunarlights.with_cipher(lunarlight_crypto::Cipher::ChaCha20Poly1305)),
        Err(Unbridged::Cipher)
    );
}

struct Stopped;

fn stopped() -> Timestamp {
    Timestamp::from_second(1_700_000_000).unwrap()
}

impl Clock for Stopped {
    fn now(&self) -> Timestamp {
        stopped()
    }
}

impl lunarlight_clock::Clock for Stopped {
    fn now(&self) -> Timestamp {
        stopped()
    }
}

#[test]
fn a_clock_answers_as_the_clock_it_bridges() {
    assert_eq!(Clock::now(&Herald(Stopped)), stopped());
    assert_eq!(
        lunarlight_clock::Clock::now(&Lunarlight(Stopped)),
        stopped()
    );
    assert_eq!(Clock::now(&Herald(Lunarlight(Stopped))), stopped());
}

#[derive(Default)]
struct Noted(Mutex<Vec<Duration>>);

impl Noted {
    fn asked(&self) -> Vec<Duration> {
        self.0.lock().unwrap().clone()
    }

    fn note(&self, duration: Duration) -> std::future::Ready<()> {
        self.0.lock().unwrap().push(duration);
        std::future::ready(())
    }
}

impl Timer for Noted {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        self.note(duration)
    }
}

impl lunarlight_clock::Timer for Noted {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        self.note(duration)
    }
}

#[test]
fn a_timer_waits_as_the_timer_it_bridges() {
    let heralds = Herald(Noted::default());
    pollster::block_on(Timer::sleep(&heralds, Duration::from_secs(30)));
    assert_eq!(heralds.0.asked(), [Duration::from_secs(30)]);
    let lunarlights = Lunarlight(Noted::default());
    pollster::block_on(lunarlight_clock::Timer::sleep(
        &lunarlights,
        Duration::from_secs(5),
    ));
    assert_eq!(lunarlights.0.asked(), [Duration::from_secs(5)]);
}

#[test]
fn each_refusal_reads_as_a_sentence() {
    let said = [
        (
            Unbridged::Expiring {
                name: "MINTED".to_owned(),
            },
            "the secret MINTED expires, and a Lunarlight secret holds no expiry",
        ),
        (
            Unbridged::Unnamed,
            "the secret has no name, and every herald secret has one",
        ),
        (
            Unbridged::Head,
            "the request is a HEAD, which herald does not send",
        ),
        (
            Unbridged::Addressed,
            "the request is held to the addresses it may connect to, which a herald request does not hold",
        ),
        (
            Unbridged::Bytes,
            "a value is bytes, which herald binds and reads none of",
        ),
        (
            Unbridged::Algorithm,
            "herald neither signs nor checks under the algorithm",
        ),
        (Unbridged::Cipher, "herald seals nothing with the cipher"),
    ];
    for (refusal, sentence) in said {
        assert_eq!(refusal.to_string(), sentence);
    }
}
