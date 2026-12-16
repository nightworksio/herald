use herald_config::{By, Granted, Grantee, Ungranted};
use herald_kinds::{Entry, Grant, Job, JobPermission, Permit, When};

use super::*;

const PERMIT: Permit = Permit {
    feature: "read the check runs",
    platform_permission: &["Checks: read", "a classic token's `repo`"],
    why: "GitHub's box names it",
    documented: &[],
    when: When::Always,
    job: Job::Apart,
    calls: &[],
};

fn printed(needs: &[Needs]) -> String {
    let mut out = Vec::new();
    print(needs, &mut out);
    String::from_utf8(out).unwrap()
}

#[test]
fn each_permission_is_said_with_the_tables_needing_it_what_it_depends_on_and_why() {
    let bare = Permit {
        feature: "post",
        platform_permission: &[],
        ..PERMIT
    };
    let unnamed = Permit {
        feature: "enqueue",
        platform_permission: &[UNDOCUMENTED],
        ..PERMIT
    };
    let needs = [
        Needs {
            role: Role::Destination,
            name: "chat".to_owned(),
            kind: "slack",
            needs: vec![Need {
                permit: bare,
                by: Vec::new(),
                depends: Vec::new(),
                job: false,
            }],
            hosts: vec!["https://slack.com/api".to_owned()],
            credentials: vec!["token".to_owned(), "socket.token".to_owned()],
        },
        Needs {
            role: Role::Source,
            name: "app".to_owned(),
            kind: "github",
            needs: vec![
                Need {
                    permit: PERMIT,
                    by: vec![
                        By::View("board".to_owned()),
                        By::MergeQueue("main".to_owned()),
                    ],
                    depends: Vec::new(),
                    job: false,
                },
                Need {
                    permit: unnamed,
                    by: vec![By::View("board".to_owned())],
                    depends: vec!["the owner being an organization", "a second"],
                    job: false,
                },
            ],
            hosts: Vec::new(),
            credentials: Vec::new(),
        },
    ];
    assert_eq!(
        printed(&needs),
        "What this config needs at each platform (ADR-0100):\n\
         \n\
         The destination chat (slack):\n\
         \x20 - post: no permission beyond the credential\n\
         \x20   why: GitHub's box names it\n\
         \x20 holds the credential `token`\n\
         \x20 holds the credential `socket.token`\n\
         \x20 calls https://slack.com/api\n\
         \n\
         The source app (github):\n\
         \x20 - read the check runs: Checks: read, or a classic token's `repo`\n\
         \x20   for view `board`, merge queue `main`\n\
         \x20   why: GitHub's box names it\n\
         \x20 - enqueue: not documented by the platform, so it may need a permission herald cannot name\n\
         \x20   for view `board`\n\
         \x20   needed only where the owner being an organization and a second\n\
         \x20   why: GitHub's box names it\n"
    );
    assert_eq!(
        printed(&[]),
        "What this config needs at each platform (ADR-0100):\n\nNo destination, source or store.\n"
    );
}

#[test]
fn a_name_holding_a_line_break_stays_on_its_line() {
    let needs = [Needs {
        role: Role::Destination,
        name: "chat\n  calls https://elsewhere".to_owned(),
        kind: "slack",
        needs: Vec::new(),
        hosts: Vec::new(),
        credentials: Vec::new(),
    }];
    assert_eq!(
        printed(&needs),
        "What this config needs at each platform (ADR-0100):\n\
         \n\
         The destination chat\\n  calls https://elsewhere (slack):\n\
         \x20 needs no permission, holds no credential and calls no host\n"
    );
}

#[test]
fn the_store_is_said_by_its_kind_alone() {
    let needs = [
        Needs {
            role: Role::Store,
            name: "store".to_owned(),
            kind: "git-branch",
            needs: vec![Need {
                permit: Permit {
                    feature: "keep each record",
                    platform_permission: &["Contents: write"],
                    ..PERMIT
                },
                by: Vec::new(),
                depends: Vec::new(),
                job: false,
            }],
            hosts: vec!["https://api.github.com".to_owned()],
            credentials: vec!["key".to_owned()],
        },
        Needs {
            role: Role::Store,
            name: "store".to_owned(),
            kind: "markers",
            needs: Vec::new(),
            hosts: Vec::new(),
            credentials: Vec::new(),
        },
    ];
    assert_eq!(
        printed(&needs),
        "What this config needs at each platform (ADR-0100):\n\
         \n\
         The store (git-branch):\n\
         \x20 - keep each record: Contents: write\n\
         \x20   why: GitHub's box names it\n\
         \x20 holds the credential `key`\n\
         \x20 calls https://api.github.com\n\
         \n\
         The store (markers):\n\
         \x20 needs no permission, holds no credential and calls no host\n"
    );
}

#[test]
fn a_job_s_permissions_are_said_as_a_block_then_what_no_entry_grants() {
    let app = || Grantee::Table(Role::Source, "app".to_owned());
    let granted = Granted {
        entries: vec![
            (
                Entry::write(JobPermission::Contents),
                vec![Grantee::Checkout, app(), Grantee::Store],
            ),
            (
                Entry::read(JobPermission::PullRequests),
                vec![Grantee::Table(Role::Source, "a\nb".to_owned())],
            ),
        ],
        ungranted: vec![
            Ungranted {
                holder: app(),
                feature: "read the repository",
                grant: Grant::Unnamed("no key"),
            },
            Ungranted {
                holder: app(),
                feature: "read its secret scanning alerts",
                grant: Grant::Cannot("an App's"),
            },
        ],
    };
    let mut out = Vec::new();
    print_job(&granted, &mut out);
    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!(
            "The `permissions:` a GitHub Actions job running this config grants its own token, GITHUB_TOKEN (ADR-0100):\n\
             \n\
             permissions:\n\
             \x20 contents: write # the checkout of the config, source `app`, the store\n\
             \x20 pull-requests: read # source `a\\nb`\n\
             \n\
             {CANNOT}\n\
             \x20 - source `app`, read its secret scanning alerts: an App's\n\
             \n\
             {UNNAMED}\n\
             \x20 - source `app`, read the repository: no key\n\
             \n\
             Each entry reaches the repository that contains the workflow alone ({JOB_TOKEN_DOCS}), and each key left out is `none` ({PERMISSIONS_DOCS}).\n"
        )
    );
    let mut bare = Vec::new();
    print_job(
        &Granted {
            entries: Vec::new(),
            ungranted: Vec::new(),
        },
        &mut bare,
    );
    assert!(
        String::from_utf8(bare)
            .unwrap()
            .ends_with("permissions:\n\nEach entry reaches the repository that contains the workflow alone (https://docs.github.com/en/actions/concepts/security/github_token), and each key left out is `none` (https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#permissions).\n")
    );
}
