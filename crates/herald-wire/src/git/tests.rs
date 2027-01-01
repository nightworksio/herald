use herald_testing::{ScriptedHttp, unscripted};
use lunarlight_http::{Headers, Response};
use serde_json::{Value, json};

use super::*;

/// The commit the branch's head is at.
const HEAD: &str = "c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1";
/// The commit made.
const MADE: &str = "c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2c2";

const ENTRIES: [Entry<'_>; 2] = [
    Entry {
        path: "a",
        text: Some("A"),
    },
    Entry {
        path: "b",
        text: None,
    },
];

fn answers(answered: &[(u16, Value)]) -> ScriptedHttp {
    let answers = answered.iter().map(|(status, body)| {
        Response::new(*status, Headers::new(), body.to_string().into_bytes())
    });
    ScriptedHttp::new(answers.collect())
}

fn branched<T>(asking: impl FnOnce(Branch<'_>) -> T) -> T {
    let token = Secret::named("GITHUB_TOKEN", "t0ken-value");
    asking(Branch {
        api: "https://git.example/api/v3",
        repository: "owner/site",
        branch: "herald-pages",
        token: &token,
    })
}

fn head(http: &ScriptedHttp) -> Result<Option<String>, Unwritten> {
    branched(|branch| pollster::block_on(branch.head(http)))
}

fn commit(http: &ScriptedHttp, onto: Onto<'_>) -> Result<String, Unwritten> {
    branched(|branch| pollster::block_on(branch.commit(http, ("herald: log 2", &ENTRIES), onto)))
}

fn called(http: &ScriptedHttp) -> Vec<String> {
    let called = http.called().into_iter();
    called
        .map(|(method, url)| format!("{method} {url}"))
        .collect()
}

#[test]
fn a_branch_s_head_is_the_commit_it_is_at_and_a_branch_not_there_has_none() {
    let there = answers(&[(
        200,
        json!({ "name": "herald-pages", "commit": { "sha": HEAD }, "protected": false }),
    )]);
    assert_eq!(head(&there), Ok(Some(HEAD.to_owned())));
    assert_eq!(
        called(&there),
        ["GET /api/v3/repos/owner/site/branches/herald-pages"]
    );
    assert_eq!(head(&answers(&[(404, json!({}))])), Ok(None));
}

#[test]
fn a_commit_on_the_head_is_one_request_of_the_files_written_and_removed() {
    let http = answers(&[(
        200,
        json!({ "data": { "createCommitOnBranch": { "commit": { "oid": MADE } } } }),
    )]);
    assert_eq!(commit(&http, Onto::Head(HEAD)), Ok(MADE.to_owned()));
    assert_eq!(called(&http), ["POST /api/graphql"]);
    let asked = &http.bodies()[0]["variables"]["input"];
    assert_eq!(asked["expectedHeadOid"], HEAD);
    assert_eq!(asked["message"], json!({ "headline": "herald: log 2" }));
    assert_eq!(
        asked["fileChanges"],
        json!({ "additions": [{ "path": "a", "contents": "QQ==" }], "deletions": [{ "path": "b" }] })
    );
}

#[test]
fn a_commit_replacing_the_head_s_files_holds_its_own_alone_on_the_head() {
    let http = answers(&[
        (
            200,
            json!({ "data": { "repository": { "id": "R1", "ref": { "target": { "oid": HEAD } } } } }),
        ),
        (201, json!({ "sha": "t2" })),
        (201, json!({ "sha": MADE })),
        (
            200,
            json!({ "data": { "updateRefs": { "clientMutationId": null } } }),
        ),
    ]);
    assert_eq!(commit(&http, Onto::Replaced(HEAD)), Ok(MADE.to_owned()));
    let bodies = http.bodies();
    assert_eq!(
        bodies[1],
        json!({ "tree": [{ "path": "a", "mode": "100644", "type": "blob", "content": "A" }] })
    );
    assert_eq!(bodies[2]["parents"], json!([HEAD]));
}

#[test]
fn a_first_commit_makes_the_branch_with_its_files_and_no_parent() {
    let http = answers(&[
        (201, json!({ "sha": "t1" })),
        (201, json!({ "sha": MADE })),
        (201, json!({})),
    ]);
    assert_eq!(commit(&http, Onto::Nothing), Ok(MADE.to_owned()));
    let below = "POST /api/v3/repos/owner/site/git";
    assert_eq!(
        called(&http),
        ["trees", "commits", "refs"].map(|made| format!("{below}/{made}"))
    );
    let bodies = http.bodies();
    assert_eq!(bodies[1]["parents"], json!([]));
    assert_eq!(
        bodies[2],
        json!({ "ref": "refs/heads/herald-pages", "sha": MADE })
    );
}

#[test]
fn a_branch_not_written_says_whether_another_moved_it_nothing_answered_or_why() {
    let stale = json!({ "data": { "createCommitOnBranch": null }, "errors": [{ "type": "STALE_DATA", "path": ["createCommitOnBranch"], "message": "Expected branch to point to another" }] });
    assert_eq!(
        commit(&answers(&[(200, stale)]), Onto::Head(HEAD)),
        Err(Unwritten::Moved)
    );
    let made = answers(&[
        (201, json!({ "sha": "t1" })),
        (201, json!({ "sha": MADE })),
        (422, json!({ "message": "Reference already exists" })),
    ]);
    assert_eq!(commit(&made, Onto::Nothing), Err(Unwritten::Moved));
    let ruled = json!({ "data": { "createCommitOnBranch": null }, "errors": [{ "type": "UNPROCESSABLE", "message": "a rule" }] });
    let refused = commit(&answers(&[(200, ruled)]), Onto::Head(HEAD));
    assert!(
        matches!(&refused, Err(Unwritten::Refused(why)) if why.starts_with("the static log's branch could not be read: ") && why.ends_with("a rule")),
        "{refused:?}"
    );
    assert_eq!(
        head(&answers(&[(500, json!({}))])),
        Err(Unwritten::Refused(
            "the static log's branch was answered with 500".to_owned()
        ))
    );
    let url = "https://git.example/api/v3/repos/owner/site/branches/herald-pages";
    assert_eq!(
        head(&answers(&[])),
        Err(Unwritten::Unreachable(unscripted(url).to_string()))
    );
}

#[test]
fn a_repository_that_is_none_is_not_asked_for() {
    let token = Secret::named("GITHUB_TOKEN", "t0ken-value");
    let branch = Branch {
        api: "https://git.example/api/v3",
        repository: "site",
        branch: "herald-pages",
        token: &token,
    };
    let http = answers(&[]);
    let unnamed = Unwritten::Refused(
        "the static log's branch could not be read: it names nothing the forge has; check the names and ids the config gives".to_owned(),
    );
    assert_eq!(pollster::block_on(branch.head(&http)), Err(unnamed.clone()));
    let committed = branch.commit(&http, ("m", &ENTRIES), Onto::Nothing);
    assert_eq!(pollster::block_on(committed), Err(unnamed));
    assert_eq!(called(&http), Vec::<String>::new());
}
