//! The status page by the forge's sign-in: the device flow and the web
//! redirect, a pending sign-in sealed in the cookie, the repositories a
//! viewer administers read once with their token and kept in a cookie
//! signed under the link key, and every way a sign-in is refused (ADR-0099
//! decision 6).

use herald_core::{
    ActivityDay, Happened, Happening, OfRepository, OnPull, PressAnswer, RunKind, Verb,
};
use herald_flows::Route;
use herald_pages::{COOKIE, Held, PENDING_PURPOSE, Pending, SIGN_IN_HEADERS};
use herald_ports::Activity as _;
use jiff::SignedDuration;
use lunarlight_crypto::Sealing;
use lunarlight_http::Headers;
use lunarlight_secret::Secret;

use super::*;

const BOTH: &str = "[\"device\", \"redirect\"]";
const SAME: (&str, &str) = ("Sec-Fetch-Site", "same-origin");
const HOST: (&str, &str) = ("Host", "herald.example");
const DEVICE_CODE: &str = r#"{"device_code":"device-value","user_code":"WDJB-MJHT","verification_uri":"https://github.com/login/device","expires_in":1800}"#;
const ADMIN: &str = r#"{"permissions":{"admin":true,"maintain":true,"push":true}}"#;
const PUSH: &str = r#"{"permissions":{"admin":false,"push":true}}"#;
const TOKEN: &str = r#"{"access_token":"viewer-value"}"#;
const UNPENDING: &str = "the status page's sign-in was asked after with no pending sign-in, or one that ended or is not sealed under the kept key";

fn pressed(repository: &str, host: &str) -> Happened {
    Happened {
        at: at(),
        run: RunKind::Server,
        did: Happening::Press {
            destination: "team".to_owned(),
            workspace: None,
            chat: "U0ADA00000".to_owned(),
            verb: Verb::Rerun,
            login: None,
            signed_in: None,
            job: None,
            pull: Some(OnPull {
                host: host.to_owned(),
                repository: repository.to_owned(),
                number: 7,
                head: None,
            }),
            answer: PressAnswer::Done,
        },
    }
}

/// An entry of the event `number` from `source`, naming the repository
/// `origin` on github.com where it names one.
fn announced(source: &str, number: u32, origin: Option<&str>) -> Happened {
    Happened {
        did: Happening::Event {
            source: source.to_owned(),
            identity: format!("github:cli/cli#{number}"),
            kind: "release".to_owned(),
            project: "cli/cli".to_owned(),
            visibility: None,
            origin: origin.map(|repository| OfRepository {
                host: "github.com".to_owned(),
                repository: repository.to_owned(),
            }),
            routes: Vec::new(),
        },
        ..pressed("cli/cli", "github.com")
    }
}

fn signing_in(flows: &str, script: Script) -> World {
    let entries = vec![
        pressed("cli/cli", "github.com"),
        pressed("cli/other", "github.com"),
        pressed("gl/only", "gitlab.com"),
        announced("gate", 9, None),
        announced("quiet", 10, Some("cli/cli")),
        announced("ci", 11, Some("cli/cli")),
        announced("ci", 12, Some("cli/app")),
        announced("gate", 13, Some("cli/other")),
    ];
    keeping(flows, script, entries)
}

#[test]
fn a_page_that_is_not_served_has_no_sign_in_either() {
    let unserved = config_of(BOTH, false);
    let world = World::with(unserved, Script::default());
    for route in [
        Route::SignInByDevice,
        Route::SignInDone,
        Route::SignInByRedirect,
        Route::SignedIn,
    ] {
        let asked = Inbound {
            method: route.method().as_str(),
            ..get(route.template())
        };
        assert_eq!(world.answer(&asked), herald_flows::unrouted(), "{route:?}");
    }
}

/// The config of a status page by the forge's sign-in in `flows`, served
/// where `serve` says.
fn config_of(flows: &str, serve: bool) -> Config {
    let secret = if flows.contains("redirect") {
        "client_secret = { secret = \"HERALD_STATUS_SECRET\" }\n"
    } else {
        ""
    };
    let text = format!(
        "{}[server]\nurl = \"https://herald.example/\"\n[status]\nserve = {serve}\naccess = \"sign-in\"\n[status.sign_in]\nsource = \"gate\"\nclient_id = \"Iv23liStatus\"\n{secret}flows = {flows}\n",
        config_text()
    );
    load(
        "herald.toml",
        &text,
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap()
}

fn keeping(flows: &str, script: Script, entries: Vec<Happened>) -> World {
    let world = World::with(config_of(flows, true), script).pressing();
    let mut day = ActivityDay::of(at());
    day.entries = entries;
    pollster::block_on(world.store.inner.put_activity_day(&day, None)).unwrap();
    world
}

fn posted<'a>(path: &'a str, headers: &'a [(&'a str, &'a str)], body: &'a [u8]) -> Inbound<'a> {
    Inbound {
        method: "POST",
        headers,
        body,
        ..get(path)
    }
}

fn why(answered: &Answered) -> (u16, Option<&str>) {
    (answered.reply.status, answered.refused.as_deref())
}

fn header<'a>(answered: &'a Answered, name: &str) -> Option<&'a str> {
    answered
        .reply
        .headers
        .iter()
        .find(|(named, _)| named == name)
        .map(|(_, value)| value.as_str())
}

/// The cookie `answered` sets, as a request carries it back.
fn cookie(answered: &Answered) -> String {
    let set = header(answered, "set-cookie").unwrap();
    set.split(';').next().unwrap().to_owned()
}

fn between<'a>(text: &'a str, before: &str, after: &str) -> &'a str {
    let start = text.find(before).unwrap() + before.len();
    let rest = &text[start..];
    &rest[..rest.find(after).unwrap()]
}

fn body(answered: &Answered) -> String {
    String::from_utf8(answered.reply.body.clone()).unwrap()
}

/// The device flow begun, and the cookie and the form's token it answers
/// with.
fn begun(world: &World) -> (String, String) {
    let shown = world.answer(&posted("/status/device", &[HOST, SAME], b""));
    assert_eq!(shown.reply.status, 200, "{shown:?}");
    (
        cookie(&shown),
        between(&body(&shown), "name=\"token\" value=\"", "\"").to_owned(),
    )
}

fn done(world: &World, cookie: &str, token: &str) -> Answered {
    let form = format!("token={token}");
    world.answer(&posted(
        "/status/device/done",
        &[HOST, SAME, ("Cookie", cookie)],
        form.as_bytes(),
    ))
}

fn page(world: &World, cookie: &str) -> Answered {
    world.answer(&Inbound {
        headers: &[HOST, ("Cookie", cookie)],
        ..get("/status")
    })
}

#[test]
fn a_viewer_signs_in_by_the_device_flow_and_sees_the_presses_and_events_of_repositories_they_administer()
 {
    let script = Script::answering(&[
        ("/login/device/code", 200, DEVICE_CODE),
        (
            "/login/oauth/access_token",
            200,
            r#"{"error":"authorization_pending"}"#,
        ),
        ("/login/oauth/access_token", 200, TOKEN),
        ("/repos/cli/cli", 200, ADMIN),
        ("/repos/cli/other", 200, PUSH),
    ]);
    let world = signing_in(BOTH, script.clone());
    let offered = page(&world, "");
    assert_eq!(offered.reply.status, 200);
    let offering = body(&offered);
    assert!(offering.contains("action=\"/status/device\""), "{offering}");
    assert!(offering.contains("href=\"/status/redirect\""), "{offering}");
    for (name, value) in SIGN_IN_HEADERS {
        assert_eq!(header(&offered, name), Some(value), "{name}");
    }
    let shown = world.answer(&posted("/status/device", &[HOST, SAME], b""));
    let set = header(&shown, "set-cookie").unwrap();
    assert!(set.starts_with(&format!("{COOKIE}=p.")), "{set}");
    assert!(
        set.ends_with("; Max-Age=900; Path=/; Secure; HttpOnly; SameSite=Lax"),
        "{set}"
    );
    let showing = body(&shown);
    assert!(showing.contains("<code>WDJB-MJHT</code>"), "{showing}");
    assert!(!set.contains("device-value") && !showing.contains("device-value"));
    let cookie = cookie(&shown);
    let token = between(&showing, "name=\"token\" value=\"", "\"").to_owned();
    let waiting = done(&world, &cookie, &token);
    assert_eq!(waiting.reply.status, 200);
    assert!(body(&waiting).contains("The forge has not seen the code entered yet."));
    let signed = done(&world, &cookie, &token);
    assert_eq!(signed.reply.status, 200, "{signed:?}");
    assert!(body(&signed).contains("http-equiv=\"refresh\" content=\"0;url=/status\""));
    let set = header(&signed, "set-cookie").unwrap();
    assert!(set.starts_with(&format!("{COOKIE}=v.")), "{set}");
    assert!(
        set.ends_with("; Max-Age=3600; Path=/; Secure; HttpOnly; SameSite=Strict"),
        "{set}"
    );
    let seen = script.seen();
    assert!(seen[3].ends_with("/repos/cli/cli") && seen[4].ends_with("/repos/cli/other"));
    assert_eq!(seen.len(), 5, "{seen:?}");
    let asked = script.asked();
    assert!(
        asked[3]
            .iter()
            .any(|(_, value)| value == "Bearer viewer-value"),
        "{asked:?}"
    );
    let viewed = self::cookie(&signed);
    let shown = page(&world, &viewed);
    let showing = body(&shown);
    assert_eq!(shown.reply.status, 200);
    assert!(showing.contains("of github.com/cli/cli#7"), "{showing}");
    assert!(
        !showing.contains("cli/other") && !showing.contains("gitlab.com"),
        "{showing}"
    );
    assert!(showing.contains("github:cli/cli#10"), "{showing}");
    for unshown in ["#9", "#11", "#12", "#13"] {
        assert!(
            !showing.contains(&format!("github:cli/cli{unshown}")),
            "{unshown}: {showing}"
        );
    }
    world.at(at() + SignedDuration::from_hours(1));
    assert!(body(&page(&world, &viewed)).contains("Sign in with a code"));
}

#[test]
fn a_viewer_signs_in_by_the_redirect_with_a_state_and_pkce_and_comes_back_to_the_page_alone() {
    let script = Script::answering(&[
        ("/login/oauth/access_token", 200, TOKEN),
        ("/repos/cli/cli", 200, ADMIN),
        ("/repos/cli/other", 200, ADMIN),
    ]);
    let world = signing_in("[\"redirect\"]", script.clone());
    let sent = world.answer(&get("/status/redirect"));
    assert_eq!(sent.reply.status, 303);
    let location = header(&sent, "location").unwrap();
    assert!(
        location.starts_with("https://github.com/login/oauth/authorize?client_id=Iv23liStatus&redirect_uri=https%3A%2F%2Fherald.example%2Fstatus%2Fsigned-in&state="),
        "{location}"
    );
    let state = between(location, "&state=", "&");
    let challenge = between(&format!("{location}&"), "&code_challenge=", "&").to_owned();
    let lax = header(&sent, "set-cookie").unwrap();
    assert!(
        lax.ends_with("; Max-Age=600; Path=/; Secure; HttpOnly; SameSite=Lax"),
        "{lax}"
    );
    let pending = cookie(&sent);
    let query = format!("code=the-code&state={state}");
    let back = world.answer(&Inbound {
        query: Some(&query),
        headers: &[HOST, ("Cookie", &pending)],
        ..get("/status/signed-in")
    });
    assert_eq!(back.reply.status, 200, "{back:?}");
    let exchanged = String::from_utf8(script.bodies()[0].clone()).unwrap();
    assert!(exchanged.contains("client_secret=client-secret-value&code=the-code&redirect_uri=https%3A%2F%2Fherald.example%2Fstatus%2Fsigned-in&code_verifier="), "{exchanged}");
    let ended = format!("{exchanged}&");
    let verifier = between(&ended, "code_verifier=", "&");
    assert_eq!(herald_core::challenge(verifier), challenge);
    let showing = body(&page(&world, &cookie(&back)));
    assert!(showing.contains("cli/other") && showing.contains("github.com/cli/cli"));
    assert!(!showing.contains("gitlab.com"));
    let again = world.answer(&Inbound {
        query: Some(&query),
        headers: &[HOST, ("Cookie", &pending)],
        ..get("/status/signed-in")
    });
    assert_eq!(again.reply.status, 403);
}

#[test]
fn a_sign_in_posted_from_another_site_is_refused_before_the_forge_is_asked() {
    let script = Script::answering(&[("/login/device/code", 200, DEVICE_CODE)]);
    let world = signing_in(BOTH, script.clone());
    let refused = "the status page's sign-in was posted from another site, or named none";
    for headers in [
        &[HOST][..],
        &[HOST, ("Sec-Fetch-Site", "cross-site")],
        &[HOST, ("Sec-Fetch-Site", "same-site")],
        &[HOST, ("Origin", "https://evil.example")],
        &[HOST, ("Origin", "null")],
    ] {
        let answered = world.answer(&posted("/status/device", headers, b""));
        assert_eq!(why(&answered), (403, Some(refused)), "{headers:?}");
        let done = world.answer(&posted("/status/device/done", headers, b""));
        assert_eq!(why(&done), (403, Some(refused)), "{headers:?}");
    }
    assert_eq!(script.seen(), Vec::<String>::new());
    let origin = world.answer(&posted(
        "/status/device",
        &[HOST, ("Origin", "https://herald.example")],
        b"",
    ));
    assert_eq!(origin.reply.status, 200, "{origin:?}");
}

#[test]
fn a_done_press_with_no_pending_sign_in_of_its_own_or_another_token_signs_nobody_in() {
    let script = Script::answering(&[
        ("/login/device/code", 200, DEVICE_CODE),
        (
            "/login/oauth/access_token",
            200,
            r#"{"error":"access_denied"}"#,
        ),
        ("/login/device/code", 200, DEVICE_CODE),
    ]);
    let world = signing_in(BOTH, script.clone());
    let (cookie, token) = begun(&world);
    assert_eq!(why(&done(&world, "", &token)), (403, Some(UNPENDING)));
    assert_eq!(
        why(&done(&world, "theme=dark", &token)),
        (403, Some(UNPENDING))
    );
    let redirected = world.answer(&get("/status/redirect"));
    assert_eq!(
        why(&done(&world, &self::cookie(&redirected), &token)),
        (403, Some(UNPENDING))
    );
    let forged = format!(
        "{COOKIE}={}",
        Held::Pending(b"sealedforged".to_vec()).value()
    );
    assert_eq!(why(&done(&world, &forged, &token)), (403, Some(UNPENDING)));
    assert_eq!(
        why(&done(&world, &cookie, "another")),
        (
            403,
            Some("the status page's Done form carried no token, or not the pending sign-in's")
        )
    );
    let denied = done(&world, &cookie, &token);
    assert_eq!(denied.reply.status, 403);
    assert_eq!(
        header(&denied, "set-cookie"),
        Some("__Host-herald-status=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Strict")
    );
    let (later, token) = begun(&world);
    world.at(at() + SignedDuration::from_mins(15));
    assert_eq!(why(&done(&world, &later, &token)), (403, Some(UNPENDING)));
}

#[test]
fn a_pending_sign_in_sealed_for_another_source_or_ended_opens_nothing() {
    let world = signing_in(BOTH, Script::default());
    let key =
        pollster::block_on(herald_flows::kept_key(&world.store, Some("k".to_owned()))).unwrap();
    let sealed = |bound: &[u8], until| {
        let pending = Pending::Device {
            device_code: "device-value".to_owned(),
            user_code: "C".to_owned(),
            verification: "https://github.com/login/device".to_owned(),
            token: "t".to_owned(),
            until,
        };
        let sealing = Sealing::new(PENDING_PURPOSE, bound);
        let secret = Secret::named("the status page's link key", key.key.clone());
        let held = pollster::block_on(herald_ports::sealed_with(
            &FakeMacs,
            &secret,
            sealing,
            &pending.plain(),
        ))
        .unwrap();
        format!("{COOKIE}={}", Held::Pending(held).value())
    };
    let elsewhere = sealed(b"quiet", at() + SignedDuration::from_mins(5));
    assert_eq!(why(&done(&world, &elsewhere, "t")), (403, Some(UNPENDING)));
    let ended = sealed(b"gate", at());
    assert_eq!(why(&done(&world, &ended, "t")), (403, Some(UNPENDING)));
    let unread = format!(
        "{COOKIE}={}",
        Held::Pending(
            pollster::block_on(herald_ports::sealed_with(
                &FakeMacs,
                &Secret::named("the status page's link key", key.key.clone()),
                Sealing::new(PENDING_PURPOSE, b"gate"),
                b"not json",
            ))
            .unwrap()
        )
        .value()
    );
    assert_eq!(why(&done(&world, &unread, "t")), (403, Some(UNPENDING)));
}

#[test]
fn a_redirect_back_with_no_pending_sign_in_another_state_or_no_code_signs_nobody_in() {
    let script = Script::answering(&[
        ("/login/device/code", 200, DEVICE_CODE),
        (
            "/login/oauth/access_token",
            200,
            r#"{"error":"bad_verification_code"}"#,
        ),
    ]);
    let world = signing_in(BOTH, script);
    let back = |query: &str, cookie: &str| {
        world.answer(&Inbound {
            query: Some(query),
            headers: &[HOST, ("Cookie", cookie)],
            ..get("/status/signed-in")
        })
    };
    assert_eq!(why(&back("code=c&state=s", "")), (403, Some(UNPENDING)));
    let (device, _) = begun(&world);
    assert_eq!(
        why(&back("code=c&state=s", &device)),
        (403, Some(UNPENDING))
    );
    let sent = world.answer(&get("/status/redirect"));
    let state = between(header(&sent, "location").unwrap(), "&state=", "&").to_owned();
    let pending = cookie(&sent);
    let unstated = "the forge sent the viewer back with no state, or not the pending sign-in's";
    assert_eq!(
        why(&back("code=c&state=other", &pending)),
        (403, Some(unstated))
    );
    assert_eq!(why(&back("code=c", &pending)), (403, Some(unstated)));
    let state_only = format!("state={state}");
    assert_eq!(
        why(&back(&state_only, &pending)),
        (403, Some("the forge sent the viewer back with no code"))
    );
    let refused = back(&format!("code=c&state={state}"), &pending);
    assert_eq!(
        why(&refused),
        (
            403,
            Some("the forge named no token for the code it sent back: bad_verification_code")
        )
    );
    let unqueried = world.answer(&Inbound {
        headers: &[HOST, ("Cookie", &pending)],
        ..get("/status/signed-in")
    });
    assert_eq!(why(&unqueried), (403, Some(unstated)));
}

#[test]
fn a_repository_the_forge_finds_none_of_for_the_viewer_is_one_they_do_not_administer() {
    let script = Script::answering(&[
        ("/login/oauth/access_token", 200, TOKEN),
        ("/repos/cli/cli", 200, ADMIN),
        ("/repos/cli/other", 404, r#"{"message":"Not Found"}"#),
    ]);
    let world = signing_in(BOTH, script);
    let back = redirected_back(&world);
    assert_eq!(back.reply.status, 200, "{back:?}");
    let showing = body(&page(&world, &cookie(&back)));
    assert!(showing.contains("of github.com/cli/cli#7"), "{showing}");
    assert!(showing.contains("github:cli/cli#10"), "{showing}");
    assert!(!showing.contains("cli/other"), "{showing}");
    assert!(!showing.contains("github:cli/cli#13"), "{showing}");
}

#[test]
fn any_other_failed_read_of_a_repository_signs_nobody_in() {
    for (status, answered) in [
        (
            403,
            r#"{"message":"Resource protected by organization SAML enforcement"}"#,
        ),
        (401, r#"{"message":"Bad credentials"}"#),
        (500, ""),
        (502, ""),
        (200, "not json"),
    ] {
        let script = Script::answering(&[
            ("/login/oauth/access_token", 200, TOKEN),
            ("/repos/cli/cli", 200, ADMIN),
            ("/repos/cli/other", status, answered),
        ]);
        let world = signing_in(BOTH, script);
        let back = redirected_back(&world);
        assert_eq!(back.reply.status, 403, "{status}: {back:?}");
        assert!(header(&back, "set-cookie").is_none(), "{status}");
    }
}

/// The viewer sent to the forge's authorize page and sent back with a code
/// and the state the pending sign-in holds.
fn redirected_back(world: &World) -> Answered {
    let sent = world.answer(&get("/status/redirect"));
    let query = format!(
        "code=c&state={}",
        between(header(&sent, "location").unwrap(), "&state=", "&")
    );
    let pending = cookie(&sent);
    world.answer(&Inbound {
        query: Some(&query),
        headers: &[HOST, ("Cookie", &pending)],
        ..get("/status/signed-in")
    })
}

#[test]
fn a_viewer_administering_more_repositories_than_a_cookie_holds_is_not_signed_in() {
    let repositories: Vec<String> = (0..150)
        .map(|n| format!("acme/repository-{n:03}"))
        .collect();
    let mut keyed: std::collections::BTreeMap<String, lunarlight_http::Response> = repositories
        .iter()
        .map(|repository| {
            (
                format!("https://api.github.com/repos/{repository}"),
                lunarlight_http::Response::new(200, Headers::new(), ADMIN.as_bytes().to_vec()),
            )
        })
        .collect();
    keyed.insert(
        "https://github.com/login/oauth/access_token".to_owned(),
        lunarlight_http::Response::new(200, Headers::new(), TOKEN.as_bytes().to_vec()),
    );
    let entries = repositories
        .iter()
        .map(|repository| pressed(repository, "github.com"))
        .collect();
    let world = keeping(BOTH, Script::keyed(keyed), entries);
    let back = redirected_back(&world);
    assert_eq!(
        why(&back),
        (
            403,
            Some("the viewer administers more repositories the record names than one cookie holds")
        )
    );
    assert_eq!(
        header(&back, "set-cookie"),
        herald_pages::ended().as_deref()
    );
}

#[test]
fn a_viewer_s_cookie_signed_under_another_key_for_another_source_or_ended_shows_no_row() {
    let script = Script::answering(&[
        ("/login/oauth/access_token", 200, TOKEN),
        ("/repos/cli/cli", 200, ADMIN),
        ("/repos/cli/other", 200, PUSH),
    ]);
    let mut world = signing_in(BOTH, script);
    let sent = world.answer(&get("/status/redirect"));
    let query = format!(
        "code=c&state={}",
        between(header(&sent, "location").unwrap(), "&state=", "&")
    );
    let pending = cookie(&sent);
    let back = world.answer(&Inbound {
        query: Some(&query),
        headers: &[HOST, ("Cookie", &pending)],
        ..get("/status/signed-in")
    });
    let viewed = cookie(&back);
    let offering = "Sign in with a code";
    assert!(body(&page(&world, &pending)).contains(offering));
    let tampered = viewed.replace("v.", "v.e30");
    assert!(body(&page(&world, &tampered)).contains(offering));
    world.store.fault = Fault::ReadsLinkKey;
    assert_eq!(page(&world, &viewed).reply.status, 503);
    world.store.fault = Fault::KeepsNoLinkKey;
    assert!(body(&page(&world, &viewed)).contains(offering));
    world.store.fault = Fault::Nothing;
    pollster::block_on(herald_flows::replaced_key(
        &world.store,
        Some("new".to_owned()),
    ))
    .unwrap();
    assert!(body(&page(&world, &viewed)).contains(offering));
}

#[test]
fn a_viewer_signed_in_through_another_source_or_for_longer_than_the_config_allows_sees_nothing() {
    let script = Script::answering(&[
        ("/login/oauth/access_token", 200, TOKEN),
        ("/repos/cli/cli", 200, ADMIN),
        ("/repos/cli/other", 200, PUSH),
    ]);
    let mut world = signing_in(BOTH, script);
    let back = redirected_back(&world);
    let viewed = cookie(&back);
    let offering = "Sign in with a code";
    let herald_config::StatusAccess::SignIn(sign_in) = &mut world.config.status.access else {
        panic!("{:?}", world.config.status.access);
    };
    sign_in.signed_in_for = SignedDuration::from_mins(5);
    assert!(body(&page(&world, &viewed)).contains(offering));
    let herald_config::StatusAccess::SignIn(sign_in) = &mut world.config.status.access else {
        panic!("{:?}", world.config.status.access);
    };
    sign_in.signed_in_for = SignedDuration::from_hours(1);
    sign_in.source = herald_core::SourceName::new("quiet");
    assert!(body(&page(&world, &viewed)).contains(offering));
}

#[test]
fn each_way_a_sign_in_cannot_be_begun_is_refused_and_named() {
    let world = signing_in(
        BOTH,
        Script::answering(&[("/login/device/code", 200, DEVICE_CODE)]),
    );
    let mut randomless = signing_in(
        BOTH,
        Script::answering(&[("/login/device/code", 200, DEVICE_CODE)]),
    );
    randomless.broken = Broken::Random;
    let randomless_why = "the system's random generator failed, so no sign-in was begun";
    assert_eq!(
        why(&randomless.answer(&posted("/status/device", &[HOST, SAME], b""))),
        (503, Some(randomless_why))
    );
    assert_eq!(
        why(&randomless.answer(&get("/status/redirect"))),
        (503, Some(randomless_why))
    );
    let first = world.answer(&posted("/status/device", &[HOST, SAME], b""));
    assert_eq!(first.reply.status, 200);
    let unscripted = world.answer(&posted("/status/device", &[HOST, SAME], b""));
    assert!(
        unscripted
            .refused
            .as_deref()
            .is_some_and(|why| why.contains(herald_testing::UNSCRIPTED)),
        "{unscripted:?}"
    );
    let mut keyless = signing_in(
        BOTH,
        Script::answering(&[("/login/device/code", 200, DEVICE_CODE)]),
    );
    keyless.store.fault = Fault::KeepsNoLinkKey;
    assert_eq!(
        why(&keyless.answer(&posted("/status/device", &[HOST, SAME], b""))),
        (
            403,
            Some(
                "the status page's sign-in was asked for where the store keeps no key to sign a viewer in under"
            )
        )
    );
    keyless.store.fault = Fault::WritesLinkKey;
    assert_eq!(keyless.answer(&get("/status/redirect")).reply.status, 503);
    let long = DEVICE_CODE.replace(
        "device-value",
        &"d".repeat(lunarlight_http::cookie::MOST_BYTES),
    );
    let crowded = signing_in(
        BOTH,
        Script::answering(&[("/login/device/code", 200, &long)]),
    );
    assert_eq!(
        why(&crowded.answer(&posted("/status/device", &[HOST, SAME], b""))),
        (
            503,
            Some("the pending sign-in's cookie is longer than a browser keeps")
        )
    );
}

#[test]
fn a_sign_in_on_a_host_reading_no_secrets_or_naming_what_the_config_lacks_is_refused() {
    let text = format!(
        "{}[server]\nurl = \"https://herald.example\"\n[status]\nserve = true\naccess = \"sign-in\"\n[status.sign_in]\nsource = \"gate\"\nclient_id = \"Iv23liStatus\"\nclient_secret = {{ secret = \"HERALD_STATUS_SECRET\" }}\nflows = {BOTH}\n",
        config_text()
    );
    let config = load(
        "herald.toml",
        &text,
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap();
    let unpressed = World::with(config.clone(), Script::default());
    assert_eq!(
        why(&unpressed.answer(&get("/status/redirect"))),
        (403, Some("this host signs no viewer in at the forge"))
    );
    let mut world = World::with(config, Script::default()).pressing();
    let sent = world.answer(&get("/status/redirect"));
    let query = format!(
        "code=c&state={}",
        between(header(&sent, "location").unwrap(), "&state=", "&")
    );
    let pending = cookie(&sent);
    let back = |world: &World| {
        world.answer(&Inbound {
            query: Some(&query),
            headers: &[HOST, ("Cookie", &pending)],
            ..get("/status/signed-in")
        })
    };
    let herald_config::StatusAccess::SignIn(sign_in) = &mut world.config.status.access else {
        panic!("{:?}", world.config.status.access);
    };
    sign_in.client_secret = Some(herald_core::SecretRef {
        secret: "HERALD_MISSING".to_owned(),
    });
    assert!(
        why(&back(&world))
            .1
            .is_some_and(|why| why.starts_with("the sign-in's client secret could not be read")),
    );
    let herald_config::StatusAccess::SignIn(sign_in) = &mut world.config.status.access else {
        panic!("{:?}", world.config.status.access);
    };
    sign_in.client_secret = None;
    assert_eq!(
        why(&back(&world)),
        (
            503,
            Some("the status page's sign-in names no client secret")
        )
    );
    world.config.server.url = None;
    assert_eq!(
        why(&world.answer(&get("/status/redirect"))),
        (
            503,
            Some(
                "the redirect sends the viewer back under [server] url, which the config does not give"
            )
        )
    );
    let herald_config::StatusAccess::SignIn(sign_in) = &mut world.config.status.access else {
        panic!("{:?}", world.config.status.access);
    };
    sign_in.client_id = "Iv23 li".to_owned();
    assert_eq!(world.answer(&get("/status/redirect")).reply.status, 503);
    let herald_config::StatusAccess::SignIn(sign_in) = &mut world.config.status.access else {
        panic!("{:?}", world.config.status.access);
    };
    sign_in.source = herald_core::SourceName::new("nowhere");
    assert_eq!(
        why(&world.answer(&get("/status/redirect"))),
        (
            503,
            Some("the status page's sign-in names no forge source of this config")
        )
    );
}

#[test]
fn each_sign_in_path_takes_its_own_method_and_only_where_its_flow_is_offered() {
    let world = signing_in(BOTH, Script::default());
    for (path, takes) in [
        ("/status/device", "POST"),
        ("/status/device/done", "POST"),
        ("/status/redirect", "GET"),
        ("/status/signed-in", "GET"),
    ] {
        let method = if takes == "GET" { "POST" } else { "GET" };
        let answered = world.answer(&Inbound {
            method,
            ..get(path)
        });
        assert_eq!(allowed(&answered), Some(takes), "{path}");
    }
    let device = signing_in("[\"device\"]", Script::default());
    assert_eq!(device.answer(&get("/status/redirect")).reply.status, 404);
    assert!(!body(&page(&device, "")).contains("redirect"));
    let redirect = signing_in("[\"redirect\"]", Script::default());
    let unoffered = redirect.answer(&posted("/status/device", &[HOST, SAME], b""));
    assert_eq!(unoffered.reply.status, 404);
    let done = redirect.answer(&posted("/status/device/done", &[HOST, SAME], b""));
    assert_eq!(done.reply.status, 404);
    assert_eq!(device.answer(&get("/status/signed-in")).reply.status, 404);
    assert_eq!(redirect.answer(&get("/status.css")).reply.status, 200);
    let mut linked = signing_in(BOTH, Script::default());
    linked.config.status.access = herald_config::StatusAccess::Link;
    assert_eq!(linked.answer(&get("/status/redirect")).reply.status, 404);
    linked.config.status.serve = false;
    assert_eq!(linked.answer(&get("/status")).reply.status, 404);
}

#[test]
fn a_sign_in_whose_record_key_or_cookie_cannot_be_read_written_or_signed_signs_nobody_in() {
    let script = Script::answering(&[
        ("/login/device/code", 200, DEVICE_CODE),
        ("/login/oauth/access_token", 200, TOKEN),
        ("/login/oauth/access_token", 200, TOKEN),
        ("/login/oauth/access_token", 200, TOKEN),
    ]);
    let mut world = keeping(BOTH, script, Vec::new());
    let unkeyed = format!("{COOKIE}=v.e30.AQ");
    assert!(body(&page(&world, &unkeyed)).contains("Sign in with a code"));
    let (cookie, token) = begun(&world);
    world.store.fault = Fault::ReadsActivity;
    let unread = done(&world, &cookie, &token);
    assert!(
        why(&unread)
            .1
            .is_some_and(|why| why.starts_with("the activity record could not be read")),
        "{unread:?}"
    );
    world.store.fault = Fault::Nothing;
    world.broken = Broken::Sign;
    let unsigned = done(&world, &cookie, &token);
    assert!(
        why(&unsigned)
            .1
            .is_some_and(|why| why.starts_with("the viewer's cookie could not be signed")),
        "{unsigned:?}"
    );
    world.broken = Broken::Nothing;
    world.store.fault = Fault::KeepsNoActivity;
    let unrecorded = done(&world, &cookie, &token);
    assert_eq!(unrecorded.reply.status, 200, "{unrecorded:?}");
    world.store.fault = Fault::Nothing;
    world.broken = Broken::Seal;
    let unsealed = world.answer(&get("/status/redirect"));
    assert!(
        why(&unsealed)
            .1
            .is_some_and(|why| why.starts_with("the pending sign-in could not be sealed")),
        "{unsealed:?}"
    );
}
