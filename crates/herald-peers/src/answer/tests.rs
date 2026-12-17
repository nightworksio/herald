use lunarlight_signature::digest::Hash;
use lunarlight_signature::message::{BaseError, Refused};

use super::*;
use crate::message::Covered;

const DOMAIN: &str = "herald.example";
const URL: &str = "https://herald.example/.well-known/herald";
const BODY: &[u8] = b"{\"version\":1}";
const NOW: i64 = 1_800_000_000;

fn second(at: i64) -> Timestamp {
    Timestamp::from_second(at).unwrap_or_default()
}

fn bounds() -> Bounds {
    Bounds {
        fields: 8192,
        now: second(NOW),
        skew: 300,
        longest: 1200,
    }
}

fn signed(
    components: Vec<Component>,
    key: &Key,
    created: i64,
    expires: i64,
) -> Vec<(String, String)> {
    let mut fields = vec![
        (CONTENT_TYPE.to_owned(), "application/json".to_owned()),
        (CONTENT_DIGEST.to_owned(), Hash::Sha256.field(BODY)),
    ];
    let covered = Covered {
        components,
        created: second(created),
        expires: second(expires),
        nonce: None,
        keyid: method(DOMAIN, key),
    };
    fields.extend(covered.fields(&[7; 64]).unwrap());
    fields
}

fn answer<'a>(fields: &'a [(String, String)], body: &'a [u8]) -> Answer<'a> {
    Answer {
        method: "GET",
        url: URL,
        status: 200,
        fields,
        body,
    }
}

#[test]
fn an_answer_signed_by_a_trusted_key_over_what_is_demanded_is_read() {
    let keys = [[1; 32], [2; 32]];
    let fields = signed(demanded().to_vec(), &keys[1], NOW, NOW + 300);
    let (key, shown) = checked(&answer(&fields, BODY), DOMAIN, &keys, bounds()).unwrap();
    assert_eq!(key, &keys[1]);
    assert_eq!(shown.signature(), [7; 64]);
    assert!(
        String::from_utf8(shown.base().to_vec())
            .unwrap()
            .starts_with(
                "\"@status\": 200\n\"content-type\": application/json\n\"content-digest\": sha-256="
            )
    );
}

#[test]
fn an_answer_signed_by_a_key_not_trusted_is_refused() {
    let fields = signed(demanded().to_vec(), &[3; 32], NOW, NOW + 300);
    assert_eq!(
        checked(&answer(&fields, BODY), DOMAIN, &[[1; 32]], bounds()).unwrap_err(),
        Unanswered::Stranger(method(DOMAIN, &[3; 32]))
    );
    assert_eq!(
        checked(
            &answer(&fields, BODY),
            "other.example",
            &[[3; 32]],
            bounds()
        )
        .unwrap_err()
        .to_string(),
        format!(
            "the answer is signed by {}, a key not trusted",
            method(DOMAIN, &[3; 32])
        )
    );
}

#[test]
fn an_answer_whose_digest_is_missing_or_of_another_body_is_refused() {
    let keys = [[1; 32]];
    let fields = signed(demanded().to_vec(), &keys[0], NOW, NOW + 300);
    assert_eq!(
        checked(&answer(&fields, b"{}"), DOMAIN, &keys, bounds()).unwrap_err(),
        Unanswered::Undigested
    );
    let mut twice = fields.clone();
    twice.insert(2, (CONTENT_DIGEST.to_owned(), Hash::Sha256.field(b"{}")));
    assert!(matches!(
        checked(&answer(&twice, BODY), DOMAIN, &keys, bounds()).unwrap_err(),
        Unanswered::Undigested
    ));
    let unsigned: Vec<(String, String)> = fields
        .iter()
        .filter(|(name, _)| name != CONTENT_DIGEST)
        .cloned()
        .collect();
    assert_eq!(
        checked(&answer(&unsigned, BODY), DOMAIN, &keys, bounds()).unwrap_err(),
        Unanswered::Refused(Refusal::Base(BaseError::Missing {
            component: CONTENT_DIGEST.to_owned()
        }))
    );
    assert_eq!(
        Unanswered::Undigested.to_string(),
        "the answer carries no digest of its body"
    );
}

#[test]
fn a_digest_longer_than_the_fields_read_is_refused() {
    let keys = [[1; 32]];
    let mut fields = signed(demanded().to_vec(), &keys[0], NOW, NOW + 300);
    fields[1].1 = format!(
        "{}{}",
        "unixsum=:AAAA:, ".repeat(64),
        Hash::Sha256.field(BODY)
    );
    let longest_other = fields
        .iter()
        .filter(|(name, _)| name != CONTENT_DIGEST)
        .map(|(_, value)| value.len())
        .max()
        .unwrap();
    let mut room = bounds();
    room.fields = fields[1].1.len();
    assert!(checked(&answer(&fields, BODY), DOMAIN, &keys, room).is_ok());
    room.fields -= 1;
    assert!(longest_other < room.fields);
    assert_eq!(
        checked(&answer(&fields, BODY), DOMAIN, &keys, room).unwrap_err(),
        Unanswered::Undigested
    );
}

#[test]
fn an_answer_covering_too_little_or_out_of_its_time_is_refused() {
    let keys = [[1; 32]];
    let refused = |components: Vec<Component>, created: i64, expires: i64| {
        let fields = signed(components, &keys[0], created, expires);
        checked(&answer(&fields, BODY), DOMAIN, &keys, bounds()).unwrap_err()
    };
    let without_uri: Vec<Component> = demanded().into_iter().take(3).collect();
    assert_eq!(
        refused(without_uri, NOW, NOW + 300),
        Unanswered::Refused(Refusal::Refused(Refused::Uncovered {
            component: "@target-uri".to_owned()
        }))
    );
    assert_eq!(
        refused(demanded().to_vec(), NOW + 301, NOW + 600),
        Unanswered::Refused(Refusal::Refused(Refused::Early))
    );
    assert_eq!(
        refused(demanded().to_vec(), NOW - 1200, NOW - 301),
        Unanswered::Refused(Refusal::Refused(Refused::Expired))
    );
    assert_eq!(
        refused(demanded().to_vec(), NOW, NOW + 1201),
        Unanswered::Refused(Refusal::Refused(Refused::Lasting))
    );
    assert_eq!(
        Unanswered::Refused(Refusal::Refused(Refused::Early)).to_string(),
        "the signature was made later than now"
    );
}

#[test]
fn an_unsigned_answer_is_refused() {
    let fields = vec![(CONTENT_DIGEST.to_owned(), Hash::Sha256.field(BODY))];
    assert_eq!(
        checked(&answer(&fields, BODY), DOMAIN, &[[1; 32]], bounds()).unwrap_err(),
        Unanswered::Refused(Refusal::Refused(Refused::Unsigned))
    );
}

fn unmodified(fields: &[(String, String)]) -> Answer<'_> {
    Answer {
        method: "GET",
        url: URL,
        status: 304,
        fields,
        body: &[],
    }
}

fn tagged(components: Vec<Component>, key: &Key, etag: &str) -> Vec<(String, String)> {
    let mut fields = vec![(ETAG.to_owned(), etag.to_owned())];
    let covered = Covered {
        components,
        created: second(NOW),
        expires: second(NOW + 300),
        nonce: None,
        keyid: method(DOMAIN, key),
    };
    fields.extend(covered.fields(&[7; 64]).unwrap());
    fields
}

#[test]
fn an_unchanged_answer_signed_over_its_status_tag_and_url_is_read_without_a_digest() {
    let keys = [[1; 32]];
    let fields = tagged(demanded_unchanged().to_vec(), &keys[0], "\"1.0.2\"");
    let (key, shown) =
        unchanged(&unmodified(&fields), DOMAIN, &keys, bounds(), "\"1.0.2\"").unwrap();
    assert_eq!(key, &keys[0]);
    assert_eq!(
        String::from_utf8(shown.base().to_vec()).unwrap(),
        format!(
            "\"@status\": 304\n\"etag\": \"1.0.2\"\n\"@target-uri\";req: {URL}\n\"@signature-params\": {}",
            shown.input().params().unwrap()
        )
    );
    assert_eq!(
        unchanged(
            &unmodified(&fields),
            DOMAIN,
            &[[2; 32]],
            bounds(),
            "\"1.0.2\""
        )
        .unwrap_err(),
        Unanswered::Stranger(method(DOMAIN, &keys[0]))
    );
}

#[test]
fn an_unchanged_answer_of_another_tag_or_covering_too_little_is_refused() {
    let keys = [[1; 32]];
    let fields = tagged(demanded_unchanged().to_vec(), &keys[0], "\"1.0.2\"");
    assert_eq!(
        unchanged(&unmodified(&fields), DOMAIN, &keys, bounds(), "\"0.0.2\"").unwrap_err(),
        Unanswered::Retagged
    );
    assert_eq!(
        Unanswered::Retagged.to_string(),
        "the answer says nothing changed of another entity tag than the one asked for"
    );
    for left_out in demanded_unchanged() {
        let components = demanded_unchanged()
            .into_iter()
            .filter(|component| *component != left_out)
            .collect();
        let fields = tagged(components, &keys[0], "\"1.0.2\"");
        assert_eq!(
            unchanged(&unmodified(&fields), DOMAIN, &keys, bounds(), "\"1.0.2\"").unwrap_err(),
            Unanswered::Refused(Refusal::Refused(Refused::Uncovered {
                component: left_out.name().to_owned()
            }))
        );
    }
    let unsigned = [(ETAG.to_owned(), "\"1.0.2\"".to_owned())];
    assert_eq!(
        unchanged(&unmodified(&unsigned), DOMAIN, &keys, bounds(), "\"1.0.2\"").unwrap_err(),
        Unanswered::Refused(Refusal::Refused(Refused::Unsigned))
    );
    let mut late = bounds();
    late.now = second(NOW + 1000);
    assert_eq!(
        unchanged(&unmodified(&fields), DOMAIN, &keys, late, "\"1.0.2\"").unwrap_err(),
        Unanswered::Refused(Refusal::Refused(Refused::Expired))
    );
}

#[test]
fn an_answer_s_entity_tag_is_read_only_where_its_signature_covers_it() {
    let keys = [[1; 32]];
    let mut covering = demanded().to_vec();
    covering.push(Component::field(ETAG));
    let mut fields = signed(covering, &keys[0], NOW, NOW + 300);
    fields.push((ETAG.to_owned(), "\"3.0.2\"".to_owned()));
    let read = answer(&fields, BODY);
    let (_, shown) = checked(&read, DOMAIN, &keys, bounds()).unwrap();
    assert_eq!(entity_tag(&read, &shown).as_deref(), Some("\"3.0.2\""));
    let mut uncovered = signed(demanded().to_vec(), &keys[0], NOW, NOW + 300);
    uncovered.push((ETAG.to_owned(), "\"3.0.2\"".to_owned()));
    let read = answer(&uncovered, BODY);
    let (_, shown) = checked(&read, DOMAIN, &keys, bounds()).unwrap();
    assert_eq!(entity_tag(&read, &shown), None);
}
