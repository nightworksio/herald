use lunarlight_signature::message::MOST_FIELD_BYTES;

use super::*;

fn fields(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

fn request(fields: &[(String, String)]) -> Message<'_> {
    Message {
        method: "POST",
        url: "https://Example.com:443/foo?param=Value&Pet=dog",
        status: None,
        fields,
    }
}

fn response(fields: &[(String, String)]) -> Message<'_> {
    Message {
        status: Some(200),
        ..request(fields)
    }
}

fn second(at: i64) -> Timestamp {
    Timestamp::from_second(at).unwrap_or_default()
}

fn covered(components: Vec<Component>) -> Covered {
    Covered {
        components,
        created: second(1_618_884_473),
        expires: second(1_618_884_773),
        nonce: None,
        keyid: "z6Mkkey".to_owned(),
    }
}

fn signed(signing: &Covered, base: &[(String, String)], signature: &[u8]) -> Vec<(String, String)> {
    let mut all = base.to_vec();
    all.extend(signing.fields(signature).unwrap());
    all
}

const PARAMS: &str =
    r#"created=1618884473;expires=1618884773;keyid="z6Mkkey";alg="ed25519";tag="herald""#;

#[test]
fn the_base_lists_each_part_then_herald_s_params_as_the_rfc_s_example_does() {
    let held = fields(&[
        ("Date", "Tue, 20 Apr 2021 02:07:55 GMT"),
        ("Content-Type", "application/json"),
        ("Content-Length", "18"),
    ]);
    let signing = covered(vec![
        Component::field("date"),
        Component::Method,
        Component::Path,
        Component::Authority,
        Component::field("content-type"),
        Component::field("content-length"),
    ]);
    let base = signing.base(&request(&held)).unwrap_or_default();
    assert_eq!(
        String::from_utf8(base).unwrap_or_default(),
        format!(
            "\"date\": Tue, 20 Apr 2021 02:07:55 GMT\n\"@method\": POST\n\"@path\": /foo\n\"@authority\": example.com\n\"content-type\": application/json\n\"content-length\": 18\n\"@signature-params\": (\"date\" \"@method\" \"@path\" \"@authority\" \"content-type\" \"content-length\");{PARAMS}"
        )
    );
}

#[test]
fn herald_s_fields_carry_a_nonce_before_the_key_under_its_label() {
    let mut signing = covered(vec![Component::Method]);
    signing.nonce = Some("n-1".to_owned());
    assert_eq!(
        signing.fields(b"sig"),
        Ok([
            (
                "signature-input".to_owned(),
                r#"herald=("@method");created=1618884473;expires=1618884773;nonce="n-1";keyid="z6Mkkey";alg="ed25519";tag="herald""#
                    .to_owned()
            ),
            ("signature".to_owned(), "herald=:c2ln:".to_owned()),
        ])
    );
}

#[test]
fn a_field_s_values_are_trimmed_and_joined_in_order_whatever_its_case() {
    let held = fields(&[("X-A", " one\t"), ("x-b", "other"), ("x-a", "two ")]);
    assert_eq!(request(&held).field("x-a").as_deref(), Some("one, two"));
    assert_eq!(request(&held).field("x-c"), None);
    let folded = fields(&[("X-A", "one,\r\n two"), ("x-a", "three")]);
    assert_eq!(
        request(&folded).field("x-a").as_deref(),
        Some("one, two, three")
    );
}

#[test]
fn a_response_covers_the_request_it_answers_through_req_and_reads_back() {
    let held = fields(&[("Content-Type", "application/json")]);
    let signing = covered(vec![
        Component::Status,
        Component::field("content-type"),
        Component::Method.of_request(),
        Component::TargetUri.of_request(),
    ]);
    let base = String::from_utf8(signing.base(&response(&held)).unwrap()).unwrap();
    assert_eq!(
        base,
        format!(
            "\"@status\": 200\n\"content-type\": application/json\n\"@method\";req: POST\n\"@target-uri\";req: https://example.com/foo?param=Value&Pet=dog\n\"@signature-params\": (\"@status\" \"content-type\" \"@method\";req \"@target-uri\";req);{PARAMS}"
        )
    );
    let all = signed(&signing, &held, b"sig");
    let shown = presented(&response(&all), MOST_FIELD_BYTES).unwrap();
    assert_eq!(shown.input(), &signing.input());
    assert_eq!(shown.keyid(), "z6Mkkey");
    assert_eq!(shown.signature(), b"sig");
    assert_eq!(shown.base(), base.as_bytes());
    assert_eq!(
        signing.base(&request(&held)),
        Err(BaseError::Missing {
            component: "@status".to_owned()
        })
    );
}

#[test]
fn herald_s_signature_is_found_by_its_tag_among_others() {
    let held = fields(&[
        ("Signature-Input", r#"other=("@method");tag="else""#),
        ("Signature", "other=:AAAA:"),
    ]);
    let signing = covered(vec![Component::Method]);
    let all = signed(&signing, &held, b"sig");
    let shown = presented(&request(&all), MOST_FIELD_BYTES).unwrap();
    assert_eq!(shown.signature(), b"sig");
    assert_eq!(
        presented(&request(&held), MOST_FIELD_BYTES),
        Err(Refusal::Refused(Refused::Unsigned))
    );
}

#[test]
fn a_signature_naming_no_key_or_over_a_part_the_message_lacks_is_refused() {
    let keyless = fields(&[
        ("Signature-Input", r#"herald=("@method");tag="herald""#),
        ("Signature", "herald=:AAAA:"),
    ]);
    assert_eq!(
        presented(&request(&keyless), MOST_FIELD_BYTES),
        Err(Refusal::Keyless)
    );
    let signing = covered(vec![Component::field("content-digest")]);
    let all = signed(&signing, &[], b"sig");
    assert_eq!(
        presented(&request(&all), MOST_FIELD_BYTES),
        Err(Refusal::Base(BaseError::Missing {
            component: "content-digest".to_owned()
        }))
    );
}

#[test]
fn herald_demands_ed25519_both_times_the_skew_and_the_longest_life() {
    let signing = covered(vec![Component::Method]);
    let all = signed(&signing, &[], b"sig");
    let shown = presented(&request(&all), MOST_FIELD_BYTES).unwrap();
    let components = [Component::Method];
    let minute = SignedDuration::from_mins(1);
    let live = demands(&components, false, minute, SignedDuration::from_mins(5));
    let now = second(1_618_884_500);
    assert_eq!(shown.meets(&live, now), Ok(()));
    for (demanded, at, refused) in [
        (
            demands(&components, true, minute, SignedDuration::from_mins(5)),
            now,
            Refused::Unnonced,
        ),
        (
            demands(&components, false, minute, SignedDuration::from_mins(4)),
            now,
            Refused::Lasting,
        ),
        (live, second(1_618_884_773 + 61), Refused::Expired),
        (live, second(1_618_884_473 - 61), Refused::Early),
    ] {
        assert_eq!(shown.meets(&demanded, at), Err(Refusal::Refused(refused)));
    }
    assert_eq!(live.alg, Some("ed25519"));
    assert!(live.created && live.expires);
}

#[test]
fn every_refusal_of_herald_s_own_reads_as_a_sentence() {
    for (refused, text) in [
        (Refusal::Keyless, "the signature names no key"),
        (
            Refusal::Refused(Refused::Unsigned),
            "the message carries no signature tagged herald",
        ),
        (
            Refusal::Refused(Refused::Expired),
            "the signature has expired",
        ),
        (
            Refusal::Base(BaseError::Target),
            "the request's target is not an absolute URI with a host and no user information",
        ),
    ] {
        assert_eq!(refused.to_string(), text);
    }
}

#[test]
fn a_part_of_a_url_that_is_no_address_has_no_base() {
    let held = fields(&[("Content-Type", "application/json")]);
    let unaddressed = Message {
        url: "https://not a host/v1/other",
        ..request(&held)
    };
    for component in [
        Component::TargetUri,
        Component::Authority,
        Component::Scheme,
        Component::Path,
        Component::Query,
    ] {
        assert_eq!(
            covered(vec![component.clone()]).base(&unaddressed),
            Err(BaseError::Target)
        );
        assert_eq!(
            covered(vec![component.clone().of_request()])
                .base(&response(&held))
                .map(|_| ()),
            Ok(())
        );
        assert_eq!(
            covered(vec![component.of_request()]).base(&Message {
                status: Some(200),
                ..unaddressed
            }),
            Err(BaseError::Target)
        );
    }
    assert!(
        covered(vec![Component::Method, Component::field("content-type")])
            .base(&unaddressed)
            .is_ok()
    );
}

const SIGNED_AT: [(&str, &str); 8] = [
    (
        "https://herald.example/api/inbox/news",
        "https://herald.example/api/inbox/news",
    ),
    (
        "https://HERALD.Example/api/inbox/news",
        "https://herald.example/api/inbox/news",
    ),
    (
        "https://herald.example:443/api/inbox/news",
        "https://herald.example/api/inbox/news",
    ),
    (
        "https://herald.example:8443/api/inbox/news",
        "https://herald.example:8443/api/inbox/news",
    ),
    (
        "https://xn--bcher-kva.example/api/inbox/news",
        "https://xn--bcher-kva.example/api/inbox/news",
    ),
    (
        "https://Bücher.example/api/inbox/news",
        "https://xn--bcher-kva.example/api/inbox/news",
    ),
    (
        "https://herald.example:0443/api/inbox/news",
        "https://herald.example/api/inbox/news",
    ),
    (
        "https://[::1]:8443/api/inbox/news",
        "https://[::1]:8443/api/inbox/news",
    ),
];

const DIGEST: &str = "sha-256=:e30=:";

#[test]
fn herald_s_request_and_answer_bases_name_the_host_and_port_a_client_sends() {
    let held = fields(&[
        ("Content-Type", "application/json"),
        ("Content-Digest", DIGEST),
    ]);
    for (url, target) in SIGNED_AT {
        let pushed = Message {
            method: "POST",
            url,
            status: None,
            fields: &held,
        };
        let answered = Message {
            method: "GET",
            status: Some(200),
            ..pushed
        };
        let base = |components: &[Component], message: &Message<'_>| {
            String::from_utf8(covered(components.to_vec()).base(message).unwrap()).unwrap()
        };
        assert_eq!(
            base(&crate::request::demanded(), &pushed),
            format!(
                "\"@method\": POST\n\"@target-uri\": {target}\n\"content-type\": application/json\n\"content-digest\": {DIGEST}\n\"@signature-params\": (\"@method\" \"@target-uri\" \"content-type\" \"content-digest\");{PARAMS}"
            ),
            "{url}"
        );
        assert_eq!(
            base(&crate::answer::demanded(), &answered),
            format!(
                "\"@status\": 200\n\"content-type\": application/json\n\"content-digest\": {DIGEST}\n\"@target-uri\";req: {target}\n\"@signature-params\": (\"@status\" \"content-type\" \"content-digest\" \"@target-uri\";req);{PARAMS}"
            ),
            "{url}"
        );
    }
}
