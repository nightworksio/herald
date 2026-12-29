#![allow(
    clippy::unused_async_trait_impl,
    reason = "a fake answers at once, and is written as the async trait it fakes"
)]

use std::collections::BTreeMap;
use std::sync::Mutex;

use herald_compose::{Answer, kinds};
use herald_config::load;
use herald_flows::{Answered, Room, Verified};
use lunarlight_rand::RandomError;

use super::*;

/// What a fake engine was asked, in words.
#[derive(Default)]
struct Asked {
    seen: Mutex<Vec<String>>,
    room: Option<Room>,
}

impl Asked {
    fn note(&self, said: String) {
        self.seen.lock().unwrap().push(said);
    }
}

impl Engine for Asked {
    async fn answer(
        &self,
        (route, named): (Route, &[&str]),
        inbound: &Inbound<'_>,
        admission: Admission,
    ) -> Answer {
        self.note(format!(
            "{route:?} {named:?} {} {} {:?} {:?} {:?} {admission:?}",
            inbound.method, inbound.path, inbound.query, inbound.body, inbound.peer
        ));
        let mut answer = Answer::from(Answered::from(Reply {
            status: 200,
            kind: "text/plain; charset=utf-8",
            body: b"answered".to_vec(),
            retry_after: Some(3),
            headers: vec![
                ("set-cookie".to_owned(), "a=1".to_owned()),
                ("set-cookie".to_owned(), "b=2".to_owned()),
                ("no header".to_owned(), "left out".to_owned()),
                ("content-security-policy".to_owned(), "own".to_owned()),
            ],
        }));
        if let Some(room) = &self.room {
            answer.refused = Some("why".to_owned());
            answer.wake = true;
            answer.left = room.place().map(|place| Left::new(job(), place));
        }
        answer
    }

    async fn round(&self, round: Round, authorization: Option<&str>) -> Answer {
        self.note(format!("{round:?} {authorization:?}"));
        Answer {
            said: vec![Told::info("ran")],
            ..refusal(200, "").into()
        }
    }
}

fn job() -> herald_flows::Job {
    herald_flows::Job::Step {
        source: herald_core::SourceName::new("app"),
        scheme: lunarlight_webhook::vendors::GITHUB,
        verified: Verified::default(),
    }
}

/// A source that gives each byte as seven.
struct Sevens;

impl Random for Sevens {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        bytes.fill(7);
        Ok(())
    }
}

const ID: &str = "07070707070707070707070707070707";

fn application(server: &str, engine: Asked, keeps: bool) -> Application<Asked> {
    let text = format!("version = 1\n[store]\nkind = \"sqlite\"\n[server]\n{server}\n");
    let unread = |_: &str| Err(String::new());
    let config = load("herald.toml", &text, &unread, &kinds()).unwrap();
    Application::new(&config, engine, keeps, Sevens).unwrap()
}

fn asking(method: &str, target: &str) -> HostRequest {
    HostRequest {
        method: method.to_owned(),
        target: target.to_owned(),
        headers: Vec::new(),
        body: Vec::new(),
        peer: None,
        admission: Admission::Once,
    }
}

fn reach(app: &Application<Asked>, asked: HostRequest) -> Reached {
    pollster::block_on(app.reach(asked))
}

fn seen(app: &Application<Asked>) -> Vec<String> {
    std::mem::take(&mut *app.engine().seen.lock().unwrap())
}

fn body(reached: &Reached) -> &str {
    std::str::from_utf8(reached.response.body()).unwrap()
}

#[test]
fn a_request_is_answered_by_the_route_it_finds_with_all_it_asked() {
    let app = application("", Asked::default(), false);
    let asked = HostRequest {
        body: b"{}".to_vec(),
        peer: Some([192, 0, 2, 7].into()),
        admission: Admission::Again,
        ..asking("POST", "/hooks/ga%74e?a=1")
    };
    let reached = reach(&app, asked);
    assert_eq!(
        (reached.response.status().as_u16(), body(&reached)),
        (200, "answered")
    );
    assert_eq!(
        seen(&app),
        [r#"Hook ["gate"] POST /hooks/ga%74e Some("a=1") [123, 125] Some(192.0.2.7) Again"#]
    );
    let headers = reached.response.headers();
    assert_eq!(headers["content-type"], "text/plain; charset=utf-8");
    assert_eq!(headers["retry-after"], "3");
    let cookies: Vec<_> = headers.get_all("set-cookie").iter().collect();
    assert_eq!(cookies, ["a=1", "b=2"]);
    assert_eq!(headers["x-request-id"], ID);
    assert_eq!(headers["content-security-policy"], "own");
    assert_eq!(headers["x-content-type-options"], "nosniff");
    reach(&app, asking("GET", "/healthz?"));
    assert_eq!(seen(&app), ["Up [] GET /healthz None [] None Once"]);
}

#[test]
fn a_head_is_answered_as_its_get_without_the_body() {
    let app = application("", Asked::default(), false);
    let reached = reach(&app, asking("HEAD", "/healthz"));
    assert_eq!(
        (reached.response.status().as_u16(), body(&reached)),
        (200, "")
    );
    assert_eq!(seen(&app), ["Up [] HEAD /healthz None [] None Once"]);
}

#[test]
fn a_path_no_route_has_and_a_method_none_takes_are_refused_in_herald_s_words() {
    let app = application("root = \"none\"", Asked::default(), false);
    for target in ["/", "/nothing", "/healthz/more", "/store", "/users/%ff"] {
        let reached = reach(&app, asking("GET", target));
        assert_eq!(
            (reached.response.status().as_u16(), body(&reached)),
            (404, "herald serves no such path here"),
            "{target}"
        );
        assert_eq!(reached.refused, None);
        assert_eq!(reached.response.headers()["x-request-id"], ID);
    }
    let refused = |method: &str, target: &str| {
        let reached = reach(&app, asking(method, target));
        assert_eq!(body(&reached), "herald does not answer this method here");
        assert_eq!(reached.response.status(), 405);
        let allowed = reached.response.headers()["allow"].to_str().unwrap();
        allowed.to_owned()
    };
    assert_eq!(refused("DELETE", "/healthz"), "GET, HEAD");
    assert_eq!(refused("GET", "/inbox"), "POST");
    assert_eq!(refused("PUT", "/hand-over/a/b"), "GET, HEAD, POST");
    assert_eq!(refused("GET", "/round/poll"), "POST");
    assert_eq!(seen(&app), Vec::<String>::new());
}

#[test]
fn a_body_too_large_or_broken_off_is_refused_and_the_log_says_why_and_of_which_request() {
    let app = application("body = \"1KiB\"", Asked::default(), false);
    let whole = HostRequest {
        body: vec![b' '; 1024],
        ..asking("POST", "/hooks/gate")
    };
    assert_eq!(reach(&app, whole.clone()).response.status(), 200);
    let large = HostRequest {
        body: vec![b' '; 1025],
        ..whole
    };
    let reached = reach(&app, large);
    assert_eq!(
        (reached.response.status().as_u16(), body(&reached)),
        (413, "herald does not take this request")
    );
    assert_eq!(
        reached.refused,
        Some(format!(
            "its body is larger than [server] body, 1024 bytes (request {ID})"
        ))
    );
    assert_eq!(app.most_body(), 1024);
    let broken = pollster::block_on(app.broken(asking("POST", "/hooks/gate")));
    assert_eq!(
        (broken.response.status().as_u16(), body(&broken)),
        (400, "herald does not take this request")
    );
    let head = Request::post("/hooks/gate").body(()).unwrap();
    let reached = pollster::block_on(app.unread(head, Unread::Late));
    assert_eq!(reached.response.status(), 408);
}

#[test]
fn what_is_no_request_is_refused_and_nothing_is_asked() {
    let app = application("", Asked::default(), false);
    let reached = reach(&app, asking("GET IT", "/healthz"));
    assert_eq!(
        (reached.response.status().as_u16(), body(&reached)),
        (400, "herald does not take this request")
    );
    let why = "it is no request herald reads: invalid HTTP method";
    assert_eq!(reached.refused.as_deref(), Some(why));
    let broken = pollster::block_on(app.broken(asking("GET IT", "/healthz")));
    assert_eq!(broken.refused.as_deref(), Some(why));
    assert_eq!(seen(&app), Vec::<String>::new());
}

#[test]
fn every_route_lies_under_the_base_and_its_root_with_its_last_slash_and_without() {
    let app = application("base = \"/herald\"", Asked::default(), true);
    let status = |target: &str| {
        reach(&app, asking("GET", target))
            .response
            .status()
            .as_u16()
    };
    assert_eq!(
        ["/herald", "/herald/", "/herald/healthz"].map(status),
        [200; 3]
    );
    assert_eq!(["/", "/healthz", "/heraldhealthz"].map(status), [404; 3]);
    assert_eq!(
        seen(&app),
        [
            "Root [] GET /herald None [] None Once",
            "Root [] GET /herald/ None [] None Once",
            "Up [] GET /herald/healthz None [] None Once"
        ]
    );
    let routes: BTreeMap<String, &Method> = app
        .routes()
        .map(|(method, template)| (template.to_owned(), method))
        .collect();
    assert!(
        routes
            .keys()
            .all(|template| template.starts_with("/herald"))
    );
    assert_eq!(routes.get("/herald/store"), Some(&&Method::POST));
    assert_eq!(routes.get("/herald/round/merge"), Some(&&Method::POST));
}

#[test]
fn a_round_is_asked_for_with_its_authorization() {
    let app = application("", Asked::default(), false);
    let asked = HostRequest {
        headers: vec![("Authorization".to_owned(), "Bearer s".to_owned())],
        ..asking("POST", "/round/housekeep")
    };
    let reached = reach(&app, asked);
    assert_eq!(reached.said, [Told::info("ran")]);
    reach(&app, asking("POST", "/round/poll"));
    assert_eq!(seen(&app), [r#"Housekeep Some("Bearer s")"#, "Poll None"]);
}

#[test]
fn what_an_answer_leaves_reaches_its_host_beside_the_response() {
    let engine = Asked {
        room: Some(Room::new(1)),
        ..Asked::default()
    };
    let app = application("", engine, false);
    let reached = reach(&app, asking("POST", "/hooks/gate"));
    assert_eq!(reached.refused, Some(format!("why (request {ID})")));
    assert!(reached.wake && reached.left.is_some());
    let full = reach(&app, asking("POST", "/hooks/gate"));
    assert!(full.left.is_none());
}

#[test]
fn what_a_host_logs_is_why_it_refused_and_then_what_a_round_did() {
    let unstarted = Reached::unstarted("no config");
    assert_eq!(unstarted.response.status(), 500);
    let why = "herald could not start: no config";
    assert_eq!(unstarted.told().collect::<Vec<_>>(), [told::refused(why)]);
    let both = Reached {
        said: vec![Told::info("ran")],
        ..unstarted
    };
    assert_eq!(
        both.told().collect::<Vec<_>>(),
        [told::refused(why), Told::info("ran")]
    );
}

#[test]
fn a_base_longer_than_a_route_may_be_serves_nothing() {
    let text = format!(
        "version = 1\n[store]\nkind = \"sqlite\"\n[server]\nbase = \"/{}\"\n",
        "a".repeat(3000)
    );
    let config = load("herald.toml", &text, &|_| Err(String::new()), &kinds()).unwrap();
    let refused = Application::new(&config, Asked::default(), false, Sevens).err();
    assert!(
        matches!(refused, Some(RouteError::Template { .. })),
        "{refused:?}"
    );
}
