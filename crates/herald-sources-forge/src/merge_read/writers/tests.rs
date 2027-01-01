use herald_kinds::{MergeReader, WRITERS_UNSAID, Writers, WritingApp};
use herald_testing::ScriptedHttp;
use lunarlight_http::{Headers, Response};
use serde_json::{Value, json};

use super::super::tests::whole::B1;
use super::super::tests::{ok, reader, refused};
use super::{MOST_BYTES, MOST_LISTED, MOST_WORKFLOWS, WORKFLOWS, Writes, written};
use crate::Forge;

fn raw(text: &str) -> Response {
    Response::new(200, Headers::new(), text.as_bytes().to_vec())
}

const JOB_WRITES: &str =
    "on: push\njobs:\n  bump:\n    permissions:\n      contents: write\n    runs-on: x\n";

const READS_ALL: &str = "on: push\npermissions: read-all\njobs:\n  test:\n    runs-on: x\n";

const UNSET: &str = "on: push\njobs:\n  test:\n    runs-on: x\n";

/// The entry `name` of a tree, a blob of `size` bytes, or a tree of its
/// own where it has none.
fn entry(name: &str, size: Option<u64>) -> Value {
    let (kind, mode) = match size {
        Some(_) => ("blob", "100644"),
        None => ("tree", "040000"),
    };
    json!({ "path": name, "type": kind, "mode": mode, "sha": B1, "size": size })
}

/// The workflows' directory holding `entries`.
fn tree(entries: &[Value]) -> Response {
    ok(&json!({ "sha": B1, "tree": entries, "truncated": false }))
}

fn listing() -> Response {
    let mut executable = entry("test.yml", Some(60));
    executable["mode"] = json!("100755");
    let mut link = entry("linked.yml", Some(10));
    link["mode"] = json!("120000");
    tree(&[
        entry("README.md", Some(10)),
        entry("bump.yml", Some(80)),
        link,
        entry("shared", None),
        executable,
        entry("unset.yaml", Some(40)),
    ])
}

fn installations() -> Response {
    ok(&json!({
        "total_count": 2,
        "installations": [
            {
                "id": 7,
                "app_id": 70,
                "app_slug": "bot",
                "client_id": "Iv23bot",
                "repository_selection": "all",
                "permissions": { "contents": "write", "metadata": "read" },
            },
            {
                "id": 8,
                "app_id": 80,
                "app_slug": "reader",
                "repository_selection": "selected",
                "permissions": { "contents": "read" },
            },
        ],
    }))
}

fn defaults(access: &str) -> Response {
    ok(
        &json!({ "default_workflow_permissions": access, "can_approve_pull_request_reviews": false }),
    )
}

fn read(forge: Forge, answers: Vec<Response>) -> (ScriptedHttp, Writers) {
    let http = ScriptedHttp::new(answers);
    let writers = pollster::block_on(reader(forge).writers(&http, "main"));
    (http, writers)
}

#[test]
fn each_workflow_whose_jobs_may_write_contents_and_each_app_installed_with_contents_write_is_named()
{
    let (http, writers) = read(
        Forge::GitHub,
        vec![
            defaults("read"),
            listing(),
            raw(JOB_WRITES),
            raw(READS_ALL),
            raw(UNSET),
            installations(),
        ],
    );
    assert_eq!(
        writers,
        Writers {
            workflows: vec![".github/workflows/bump.yml".to_owned()],
            apps: vec![WritingApp {
                name: "bot".to_owned(),
                id: 70,
                client_id: Some("Iv23bot".to_owned()),
                installation: 7,
                every: true,
            }],
            unread: Vec::new(),
        }
    );
    let urls: Vec<String> = http
        .requests()
        .iter()
        .map(|request| request.url.expose().to_string())
        .collect();
    assert_eq!(
        urls,
        [
            "https://api.github.com/repos/o/r/actions/permissions/workflow",
            "https://api.github.com/repos/o/r/git/trees/main:.github/workflows",
            "https://api.github.com/repos/o/r/contents/.github/workflows/bump.yml?ref=main",
            "https://api.github.com/repos/o/r/contents/.github/workflows/test.yml?ref=main",
            "https://api.github.com/repos/o/r/contents/.github/workflows/unset.yaml?ref=main",
            "https://api.github.com/orgs/o/installations?per_page=100",
        ]
    );
    assert_eq!(
        crate::declared::undeclared(Forge::GitHub, "https://api.github.com", &http.called()),
        Vec::<String>::new()
    );
}

#[test]
fn a_workflow_setting_no_permissions_writes_where_the_repository_s_default_does() {
    let (_, writers) = read(
        Forge::GitHub,
        vec![
            defaults("write"),
            listing(),
            raw(JOB_WRITES),
            raw(READS_ALL),
            raw(UNSET),
            installations(),
        ],
    );
    assert_eq!(
        writers.workflows,
        [".github/workflows/bump.yml", ".github/workflows/unset.yaml"]
    );
    assert_eq!(writers.unread, Vec::<String>::new());
}

#[test]
fn what_github_would_not_say_is_named_unread_with_why() {
    let (_, writers) = read(
        Forge::GitHub,
        vec![
            refused(403),
            listing(),
            raw(JOB_WRITES),
            raw("on: [push\n"),
            raw(UNSET),
            refused(404),
        ],
    );
    assert_eq!(writers.workflows, [".github/workflows/bump.yml"]);
    assert_eq!(writers.apps, Vec::new());
    assert_eq!(writers.unread.len(), 3, "{:?}", writers.unread);
    assert!(
        writers.unread[0].starts_with(
            ".github/workflows/test.yml could not be read: it is a file which is not YAML"
        ),
        "{:?}",
        writers.unread
    );
    assert!(
        writers.unread[1].starts_with(
            "whether .github/workflows/unset.yaml may write: it sets no permissions, so it takes the repository's default, and the repository's default workflow permissions could not be read: the forge refused"
        ),
        "{:?}",
        writers.unread
    );
    assert_eq!(
        writers.unread[2],
        "the Apps installed on the repository's owner could not be read: GitHub lists an organization's Apps to its owners alone and a user's to that user alone, and named none here"
    );
}

#[test]
fn a_job_s_permissions_stand_in_place_of_the_workflow_s() {
    for (text, writes) in [
        (
            "permissions: write-all\njobs:\n  a:\n    runs-on: x\n",
            Writes::Yes,
        ),
        (
            "permissions: write-all\njobs:\n  a:\n    permissions:\n      contents: read\n",
            Writes::No,
        ),
        (
            "permissions:\n  contents: write\njobs:\n  a:\n    permissions: {}\n  b:\n    runs-on: x\n",
            Writes::Yes,
        ),
        (
            "permissions:\n  pull-requests: write\njobs:\n  a:\n    runs-on: x\n",
            Writes::No,
        ),
        (
            "jobs:\n  a:\n    permissions:\n      contents: read\n  b:\n    runs-on: x\n",
            Writes::ByDefault,
        ),
        ("on: push\n", Writes::No),
        ("", Writes::No),
    ] {
        assert_eq!(written(text), Ok(writes), "{text}");
    }
}

#[test]
fn a_workflow_github_refuses_is_not_read() {
    assert_eq!(
        written("permissions:\n  - contents\njobs:\n  a:\n    runs-on: x\n"),
        Err("it is a file that is not a workflow (line 2: a value is not in the shape a runner reads a workflow in)".to_owned())
    );
    assert_eq!(
        written("jobs: {}\njobs: {}\n"),
        Err("it is a file which is not read (line 2: a mapping has a key twice)".to_owned())
    );
}

#[test]
fn a_forge_whose_reader_names_no_other_writer_says_so_and_asks_nothing() {
    for forge in [Forge::GitLab, Forge::Forgejo] {
        let (http, writers) = read(forge, Vec::new());
        assert_eq!(writers.unread, [WRITERS_UNSAID]);
        assert_eq!(http.requests().len(), 0);
    }
}

#[test]
fn a_repository_path_naming_nothing_is_asked_nothing_and_named_unread() {
    let mut nowhere = reader(Forge::GitHub);
    nowhere.origin = crate::Origin::new(Forge::GitHub, &crate::SourceOptions::default(), "../r");
    let http = ScriptedHttp::new(Vec::new());
    let writers = pollster::block_on(nowhere.writers(&http, "main"));
    assert_eq!(
        writers,
        Writers {
            workflows: Vec::new(),
            apps: Vec::new(),
            unread: vec![
                "the repository's workflow files could not be read: the repository's path \"..\" is empty or a dot segment, or holds one, which names nothing in a URL path, so it is not asked for".to_owned(),
                "the Apps installed on the repository's owner could not be read: the repository's path \"..\" is empty or a dot segment, or holds one, which names nothing in a URL path, so it is not asked for".to_owned(),
            ],
        }
    );
    assert_eq!(http.requests().len(), 0);
}

#[test]
fn a_repository_with_no_workflow_files_names_its_apps_alone() {
    let (http, writers) = read(
        Forge::GitHub,
        vec![refused(404), refused(404), installations()],
    );
    assert_eq!(writers.workflows, Vec::<String>::new());
    assert_eq!(writers.apps.len(), 1);
    assert_eq!(writers.unread, Vec::<String>::new());
    assert_eq!(http.requests().len(), 3);
}

#[test]
fn a_workflow_taking_a_default_github_does_not_say_is_named_unread() {
    let (_, writers) = read(
        Forge::GitHub,
        vec![
            refused(404),
            tree(&[entry("unset.yaml", Some(40))]),
            raw(UNSET),
            installations(),
        ],
    );
    assert_eq!(writers.workflows, Vec::<String>::new());
    assert_eq!(
        writers.unread,
        [
            "whether .github/workflows/unset.yaml may write: it sets no permissions, so it takes the repository's default, and the repository's default workflow permissions could not be read: GitHub did not say them"
        ]
    );
}

#[test]
fn workflow_files_past_herald_s_reach_are_named_unread() {
    let many: Vec<Value> = (0..=MOST_WORKFLOWS)
        .map(|index| entry(&format!("w{index}.yml"), Some(10)))
        .collect();
    let (http, writers) = read(
        Forge::GitHub,
        vec![defaults("write"), tree(&many), installations()],
    );
    assert_eq!(writers.workflows, Vec::<String>::new());
    assert_eq!(
        writers.unread,
        [format!(
            "the repository's workflow files could not be read: it holds more than {MOST_WORKFLOWS} workflow files, and herald reads no more"
        )]
    );
    assert_eq!(http.requests().len(), 3);
    let over = usize::try_from(MOST_BYTES).unwrap() + 1;
    let (http, writers) = read(
        Forge::GitHub,
        vec![
            defaults("write"),
            tree(&[
                entry("bump.yml", Some(MOST_BYTES + 1)),
                entry("test.yml", Some(10)),
            ]),
            raw(&"#".repeat(over)),
            installations(),
        ],
    );
    assert_eq!(writers.workflows, Vec::<String>::new());
    assert_eq!(
        writers.unread,
        [
            format!(
                ".github/workflows/bump.yml could not be read: it is larger than {MOST_BYTES} bytes"
            ),
            format!(
                ".github/workflows/test.yml could not be read: it is larger than {MOST_BYTES} bytes"
            ),
        ]
    );
    assert_eq!(http.requests().len(), 4);
}

#[test]
fn as_many_workflow_files_as_herald_reads_each_as_large_as_it_reads_are_read() {
    let most = usize::try_from(MOST_BYTES).unwrap();
    let listed: Vec<Value> = (0..MOST_WORKFLOWS)
        .map(|index| {
            let size = if index == 0 { MOST_BYTES } else { 10 };
            entry(&format!("w{index}.yml"), Some(size))
        })
        .collect();
    let largest = format!("{UNSET}{}", "#".repeat(most - UNSET.len()));
    let mut answers = vec![defaults("write"), tree(&listed), raw(&largest)];
    answers.extend((1..MOST_WORKFLOWS).map(|_| raw(READS_ALL)));
    answers.push(installations());
    let (http, writers) = read(Forge::GitHub, answers);
    assert_eq!(writers.workflows, [format!("{WORKFLOWS}/w0.yml")]);
    assert_eq!(writers.unread, Vec::<String>::new());
    assert_eq!(http.requests().len(), MOST_WORKFLOWS + 3);
}

#[test]
fn a_workflow_file_the_forge_does_not_answer_or_that_is_not_utf_8_is_named_unread() {
    let one = || tree(&[entry("bump.yml", Some(10))]);
    let (_, unanswered) = read(Forge::GitHub, vec![defaults("read"), one()]);
    assert_eq!(
        unanswered.unread[0],
        ".github/workflows/bump.yml could not be read: https://api.github.com/repos/o/r/contents/.github/workflows/bump.yml?[REDACTED] did not answer in time: no answer is scripted"
    );
    let garbled = Response::new(200, Headers::new(), vec![0xff, 0xfe]);
    let (_, unreadable) = read(
        Forge::GitHub,
        vec![defaults("read"), one(), garbled, installations()],
    );
    assert_eq!(
        unreadable.unread,
        [".github/workflows/bump.yml could not be read: it is not UTF-8"]
    );
}

#[test]
fn an_owner_with_as_many_installations_as_herald_reads_names_its_apps_unread() {
    let installed = |page: usize, total: usize| -> Response {
        let listed: Vec<Value> = (0..100)
            .map(|index| {
                let id = page * 100 + index;
                json!({ "id": id, "app_id": id, "app_slug": format!("a{id}"),
                    "repository_selection": "selected", "permissions": { "contents": "write" } })
            })
            .collect();
        ok(&json!({ "total_count": total, "installations": listed }))
    };
    let mut answers = vec![defaults("read"), refused(404)];
    answers.extend((0..5).map(|page| installed(page, MOST_LISTED)));
    let (_, writers) = read(Forge::GitHub, answers);
    assert_eq!(writers.apps, Vec::new());
    assert_eq!(
        writers.unread,
        [format!(
            "the Apps installed on the repository's owner could not be read: the owner has {MOST_LISTED} or more, and herald reads no more"
        )]
    );
    let mut fewer = vec![defaults("read"), refused(404)];
    let most = ok(&json!({ "total_count": 400, "installations": [] }));
    fewer.extend((0..4).map(|page| installed(page, 400)).chain([most]));
    let (_, writers) = read(Forge::GitHub, fewer);
    assert_eq!(writers.apps.len(), 400);
}

#[test]
fn a_writing_app_github_does_not_name_and_a_directory_it_cuts_are_named_unread() {
    let unnamed = json!({ "id": 7, "app_id": 70, "repository_selection": "all", "permissions": { "contents": "write" } });
    let cut = json!({ "sha": B1, "tree": [entry("bump.yml", Some(10))], "truncated": true });
    let (_, writers) = read(
        Forge::GitHub,
        vec![
            defaults("read"),
            ok(&cut),
            ok(&json!({ "total_count": 1, "installations": [unnamed] })),
        ],
    );
    assert_eq!(writers.apps, Vec::new());
    assert_eq!(
        writers.unread,
        [
            "the repository's workflow files could not be read: GitHub listed only a part of them",
            "the Apps installed on the repository's owner could not be read: the forge found no App an installation is of",
        ]
    );
}
