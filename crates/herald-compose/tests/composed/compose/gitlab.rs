//! A GitLab branch store opened through what the host offers: its API and
//! its project, each where given and else the run's own, and the token it
//! names.

use super::*;

/// The store table naming the token `VARIABLES` holds.
const NAMED: &str = "kind = \"gitlab-branch\"\ntoken = { secret = \"VARIABLES\" }";

fn gitlab_ci() -> Hosting {
    let mut host = github();
    host.vars
        .insert("CI_PROJECT_PATH".to_owned(), "group/sub/project".to_owned());
    host.vars.insert(
        "CI_API_V4_URL".to_owned(),
        "https://gitlab.example/api/v4".to_owned(),
    );
    host
}

#[test]
fn a_gitlab_branch_store_reaches_the_api_given_the_run_s_own_or_gitlab_com_s() {
    let unreached = Arc::new(Hosting {
        unreached: true,
        ..github()
    });
    assert_eq!(
        kept(&unreached, &format!("{NAMED}\nrepository = \"o/r\"")),
        Err("https://gitlab.com/api/v4 is out of reach".to_owned())
    );
    assert_eq!(
        kept(
            &unreached,
            &format!("{NAMED}\nrepository = \"o/r\"\napi = \"https://gitlab.example/api/v4/\"")
        ),
        Err("https://gitlab.example/api/v4 is out of reach".to_owned())
    );
    assert_eq!(
        kept(&unreached, NAMED),
        Err("CI_PROJECT_PATH is not set; name the store's repository, or run herald in the project's GitLab CI/CD".to_owned())
    );
    let mut unnamed = github();
    unnamed.unreached = true;
    unnamed
        .vars
        .insert("CI_PROJECT_PATH".to_owned(), "o/r".to_owned());
    assert_eq!(
        kept(&Arc::new(unnamed), NAMED),
        Err("CI_API_V4_URL is not set; give the store's api, or run herald in the project's GitLab CI/CD".to_owned())
    );
    let mut ci = gitlab_ci();
    ci.unreached = true;
    assert_eq!(
        kept(&Arc::new(ci), NAMED),
        Err("https://gitlab.example/api/v4 is out of reach".to_owned())
    );
}

#[test]
fn a_gitlab_branch_store_reads_the_token_it_names_alone() {
    assert_eq!(kept(&Arc::new(gitlab_ci()), NAMED), Ok("kept"));
    let bare = Arc::new(Hosting::default());
    assert_eq!(
        kept(
            &bare,
            "kind = \"gitlab-branch\"\nrepository = \"o/r\"\ntoken = { secret = \"STATE_TOKEN\" }"
        ),
        Err(
            "STATE_TOKEN is not set; the gitlab-branch store needs a token that may create commits through GitLab's API"
                .to_owned()
        )
    );
}
