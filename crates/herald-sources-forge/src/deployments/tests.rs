use herald_core::{Attribute, Glob};

use super::*;

const GITHUB_STATUS: &str =
    include_str!("../../fixtures/github/deployment-status-event.reference.json");
const GITHUB_MADE: &str = include_str!("../../fixtures/github/deployment-event.reference.json");
const GITLAB: &str = include_str!("../../fixtures/gitlab/deployment-hook.reference.json");
const GITLAB_APPROVED: &str =
    include_str!("../../fixtures/gitlab/deployment-approval-hook.reference.json");

fn choice(states: &[DeploymentState], announce: DeploymentAnnounce) -> DeploymentChoice {
    DeploymentChoice {
        environments: Vec::new(),
        states: states.to_vec(),
        production: None,
        announce,
    }
}

fn every(announce: DeploymentAnnounce) -> DeploymentChoice {
    choice(&DeploymentState::ALL, announce)
}

fn text<'a>(event: &'a Event, name: &str) -> Option<&'a str> {
    match event.attributes().get(name) {
        Some(Attribute::Text(text)) => Some(text),
        _ => None,
    }
}

fn repository() -> Repository {
    Repository {
        id: 7,
        name: "web".to_owned(),
        page: Some("https://forge.example/team/web".to_owned()),
    }
}

fn deployment(state: DeploymentState) -> ForgeDeployment {
    ForgeDeployment {
        id: 42,
        environment: "production".to_owned(),
        state,
        production: true,
        tier: None,
        reference: Some("v1.2.0".to_owned()),
        commit: Some("a84d88e".to_owned()),
        task: Some("deploy".to_owned()),
        creator: Some("octocat".to_owned()),
        description: Some("Deployed.".to_owned()),
        environment_url: Some("https://web.example".to_owned()),
        log_url: Some("https://ci.example/42".to_owned()),
        occurred: Timestamp::UNIX_EPOCH,
    }
}

#[test]
fn a_github_deployment_status_is_announced_in_the_state_it_reached() {
    let found = delivered(
        Forge::GitHub,
        ("deployment_status", GITHUB_STATUS.as_bytes()),
        &every(DeploymentAnnounce::Final),
    )
    .unwrap();
    assert_eq!(found.path, "octocat/example");
    let event = found.event.unwrap();
    assert_eq!(
        event.identity().as_str(),
        "github.com/1296269/deployment/42/success"
    );
    assert_eq!(event.kind(), &Kind::DEPLOYMENT);
    assert_eq!(
        event.title(),
        "Deployment of v1.2.0 to production succeeded"
    );
    assert_eq!(event.body(), "Deployment finished successfully.");
    assert_eq!(text(&event, STATE), Some("success"));
    assert_eq!(text(&event, ENVIRONMENT), Some("production"));
    assert_eq!(text(&event, VERSION), Some("v1.2.0"));
    assert_eq!(text(&event, REF), Some("v1.2.0"));
    assert_eq!(
        text(&event, COMMIT),
        Some("a84d88e7554fc1fa21bcbc4efae3c782a70d2b9d")
    );
    assert_eq!(text(&event, TASK), Some("deploy"));
    assert_eq!(text(&event, CREATOR), Some("octocat"));
    assert_eq!(text(&event, TIER), None);
    assert_eq!(
        event.attributes().get(PRODUCTION),
        Some(&Attribute::Flag(true))
    );
    assert_eq!(
        event.attributes().get(ID),
        Some(&Attribute::Number(42.into()))
    );
    assert_eq!(
        event.links().get(ENVIRONMENT).map(String::as_str),
        Some("https://test-branch.lab.acme.com")
    );
    assert_eq!(
        event.links().get(LOG_LINK).map(String::as_str),
        Some("https://example.com/deployment/42/output")
    );
}

#[test]
fn a_github_deployment_made_reads_as_pending_and_is_production_by_github_s_default() {
    let found = delivered(
        Forge::GitHub,
        ("deployment", GITHUB_MADE.as_bytes()),
        &every(DeploymentAnnounce::Each),
    )
    .unwrap();
    let event = found.event.unwrap();
    assert_eq!(
        event.identity().as_str(),
        "github.com/1296269/deployment/43"
    );
    assert_eq!(text(&event, STATE), Some("pending"));
    assert_eq!(event.title(), "Deployment of main to staging is pending");
    assert_eq!(event.body(), "");
    assert_eq!(text(&event, VERSION), None);
    assert_eq!(
        event.attributes().get(PRODUCTION),
        Some(&Attribute::Flag(false))
    );
    assert!(event.links().is_empty());
    assert!(github::production(None, "production"));
    assert!(!github::production(None, "Production"));
    assert!(!github::production(Some(false), "production"));
    assert!(github::production(Some(true), "staging"));
}

#[test]
fn a_status_github_names_no_state_herald_reads_and_one_the_choice_leaves_announce_nothing() {
    let unread = GITHUB_STATUS.replace("\"state\": \"success\"", "\"state\": \"hibernating\"");
    let found = delivered(
        Forge::GitHub,
        ("deployment_status", unread.as_bytes()),
        &every(DeploymentAnnounce::Final),
    )
    .unwrap();
    assert!(found.event.is_none());
    let found = delivered(
        Forge::GitHub,
        ("deployment_status", GITHUB_STATUS.as_bytes()),
        &choice(&[DeploymentState::Failure], DeploymentAnnounce::Final),
    )
    .unwrap();
    assert!(found.event.is_none());
    assert_eq!(found.path, "octocat/example");
}

#[test]
fn a_github_status_s_empty_description_and_log_fall_back_to_the_deployment_s_and_its_target() {
    let bare = GITHUB_STATUS
        .replace(
            "\"description\": \"Deployment finished successfully.\"",
            "\"description\": \"\"",
        )
        .replace(
            "\"log_url\": \"https://example.com/deployment/42/output\"",
            "\"log_url\": \"\"",
        )
        .replace(
            "\"target_url\": \"https://example.com/deployment/42/output\"",
            "\"target_url\": \"https://example.com/target\"",
        )
        .replace(
            "\"environment_url\": \"https://test-branch.lab.acme.com\"",
            "\"environment_url\": \"\"",
        );
    let event = delivered(
        Forge::GitHub,
        ("deployment_status", bare.as_bytes()),
        &every(DeploymentAnnounce::Final),
    )
    .unwrap()
    .event
    .unwrap();
    assert_eq!(event.body(), "Deploy request from hubot");
    assert_eq!(
        event.links().get(LOG_LINK).map(String::as_str),
        Some("https://example.com/target")
    );
    assert_eq!(event.links().get(ENVIRONMENT), None);
}

#[test]
fn github_s_states_read_in_any_case_and_gitlab_s_only_as_github_names_them() {
    assert_eq!(
        DeploymentState::github("IN_PROGRESS"),
        Some(DeploymentState::InProgress)
    );
    assert_eq!(
        DeploymentState::github("waiting"),
        Some(DeploymentState::Waiting)
    );
    assert_eq!(
        DeploymentState::github("inactive"),
        Some(DeploymentState::Inactive)
    );
    for gitlab_only in ["cancelled", "skipped", "approved", "rejected", "created"] {
        assert_eq!(DeploymentState::github(gitlab_only), None, "{gitlab_only}");
    }
    for (name, state) in [
        ("created", DeploymentState::Queued),
        ("blocked", DeploymentState::Waiting),
        ("running", DeploymentState::InProgress),
        ("success", DeploymentState::Success),
        ("failed", DeploymentState::Failure),
        ("canceled", DeploymentState::Cancelled),
        ("skipped", DeploymentState::Skipped),
        ("approved", DeploymentState::Approved),
        ("rejected", DeploymentState::Rejected),
    ] {
        assert_eq!(DeploymentState::gitlab(name), Some(state), "{name}");
    }
    assert_eq!(DeploymentState::gitlab("in_progress"), None);
    assert_eq!(DeploymentState::gitlab("cancelled"), None);
}

#[test]
fn a_gitlab_deployment_hook_is_announced_with_its_tier_and_no_reference() {
    let found = delivered(
        Forge::GitLab,
        ("Deployment Hook", GITLAB.as_bytes()),
        &every(DeploymentAnnounce::Final),
    )
    .unwrap();
    assert_eq!(found.path, "root/test-deployment-webhooks");
    let event = found.event.unwrap();
    assert_eq!(
        event.identity().as_str(),
        "10.126.0.2/30/deployment/15/success"
    );
    assert_eq!(event.title(), "Deployment to staging succeeded");
    assert_eq!(event.body(), "Add new file");
    assert_eq!(text(&event, TIER), Some("staging"));
    assert_eq!(text(&event, COMMIT), Some("279484c0"));
    assert_eq!(text(&event, CREATOR), Some("root"));
    assert_eq!(text(&event, REF), None);
    assert_eq!(text(&event, VERSION), None);
    assert_eq!(
        event.attributes().get(PRODUCTION),
        Some(&Attribute::Flag(false))
    );
    assert_eq!(
        event.links().get(LOG_LINK).map(String::as_str),
        Some("http://10.126.0.2:3000/root/test-deployment-webhooks/-/jobs/796")
    );
    assert_eq!(
        event.occurred(),
        "2021-04-28T19:50:00Z".parse::<Timestamp>().unwrap()
    );
}

#[test]
fn a_gitlab_approval_is_a_state_of_a_production_deployment() {
    let event = delivered(
        Forge::GitLab,
        ("Deployment Hook", GITLAB_APPROVED.as_bytes()),
        &every(DeploymentAnnounce::Each),
    )
    .unwrap()
    .event
    .unwrap();
    assert_eq!(text(&event, STATE), Some("approved"));
    assert_eq!(event.title(), "Deployment to production was approved");
    assert_eq!(
        event.attributes().get(PRODUCTION),
        Some(&Attribute::Flag(true))
    );
    assert_eq!(event.identity().as_str(), "10.126.0.2/30/deployment/15");
}

#[test]
fn a_gitlab_hook_with_no_time_or_an_unknown_status_announces_nothing_or_is_refused() {
    let untimed = GITLAB.replace(
        "\"status_changed_at\":\"2021-04-28T21:50:00.000+02:00\",",
        "",
    );
    let error = delivered(
        Forge::GitLab,
        ("Deployment Hook", untimed.as_bytes()),
        &every(DeploymentAnnounce::Final),
    )
    .unwrap_err();
    assert!(error.to_string().contains("names no time"), "{error}");
    let unknown = GITLAB.replace("\"status\": \"success\"", "\"status\": \"paused\"");
    let found = delivered(
        Forge::GitLab,
        ("Deployment Hook", unknown.as_bytes()),
        &every(DeploymentAnnounce::Final),
    )
    .unwrap();
    assert!(found.event.is_none());
    assert!(gitlab::production(Some("production")));
    assert!(!gitlab::production(Some("staging")));
    assert!(!gitlab::production(None));
}

#[test]
fn each_state_reached_titles_its_deployment() {
    let titles: Vec<String> = DeploymentState::ALL
        .into_iter()
        .map(|state| {
            deployment(state)
                .event("test", &repository(), DeploymentAnnounce::Final)
                .unwrap()
                .title()
                .to_owned()
        })
        .collect();
    assert_eq!(
        titles,
        [
            "Deployment of v1.2.0 to production is queued",
            "Deployment of v1.2.0 to production is pending",
            "Deployment of v1.2.0 to production waits for approval",
            "Deployment of v1.2.0 to production started",
            "Deployment of v1.2.0 to production succeeded",
            "Deployment of v1.2.0 to production failed",
            "Deployment of v1.2.0 to production could not run",
            "Deployment of v1.2.0 to production was replaced",
            "Deployment of v1.2.0 to production was cancelled",
            "Deployment of v1.2.0 to production was skipped",
            "Deployment of v1.2.0 to production was approved",
            "Deployment of v1.2.0 to production was rejected",
        ]
    );
}

#[test]
fn a_final_deployment_is_one_identity_a_state_and_each_one_for_every_state() {
    let finals: Vec<String> = [DeploymentState::Failure, DeploymentState::Success]
        .into_iter()
        .map(|state| {
            deployment(state)
                .event("test", &repository(), DeploymentAnnounce::Final)
                .unwrap()
                .identity()
                .as_str()
                .to_owned()
        })
        .collect();
    assert_eq!(
        finals,
        [
            "forge.example/7/deployment/42/failure",
            "forge.example/7/deployment/42/success"
        ]
    );
    let each = |state| {
        deployment(state)
            .event("test", &repository(), DeploymentAnnounce::Each)
            .unwrap()
            .identity()
            .clone()
    };
    assert_eq!(
        each(DeploymentState::Queued),
        each(DeploymentState::Success)
    );
    assert_eq!(
        each(DeploymentState::Success).as_str(),
        "forge.example/7/deployment/42"
    );
}

#[test]
fn a_description_is_cut_on_a_character_and_a_link_that_is_no_web_address_is_left_out() {
    let long = ForgeDeployment {
        description: Some("é".repeat(DESCRIPTION_MOST)),
        environment_url: Some("javascript:alert(1)".to_owned()),
        log_url: None,
        reference: Some("main".to_owned()),
        ..deployment(DeploymentState::Success)
    };
    let event = long
        .event("test", &repository(), DeploymentAnnounce::Final)
        .unwrap();
    assert!(event.body().len() <= DESCRIPTION_MOST);
    assert!(event.body().len() > DESCRIPTION_MOST - 2);
    assert!(event.links().is_empty());
    assert_eq!(text(&event, VERSION), None);
    let unhosted = Repository {
        page: None,
        ..repository()
    };
    let error = deployment(DeploymentState::Success)
        .event("test", &unhosted, DeploymentAnnounce::Final)
        .unwrap_err();
    assert!(error.to_string().contains("names no host"), "{error}");
}

#[test]
fn a_deployment_of_a_repository_whose_name_is_blank_is_no_event() {
    let unnamed = Repository {
        name: " ".to_owned(),
        ..repository()
    };
    let error = deployment(DeploymentState::Success)
        .event("test", &unnamed, DeploymentAnnounce::Final)
        .unwrap_err();
    assert!(
        matches!(error, SourceError::Invalid { what: "test", .. }),
        "{error}"
    );
}

#[test]
fn a_choice_takes_a_deployment_by_its_state_environment_and_whether_it_is_production() {
    let mut chosen = choice(&[DeploymentState::Success], DeploymentAnnounce::Final);
    assert!(chosen.takes("production", true, DeploymentState::Success));
    assert!(!chosen.takes("production", true, DeploymentState::Failure));
    chosen.production = Some(false);
    assert!(!chosen.takes("production", true, DeploymentState::Success));
    assert!(chosen.takes("staging", false, DeploymentState::Success));
    chosen.environments = vec![Glob::new("review/*").unwrap()];
    assert!(!chosen.takes("staging", false, DeploymentState::Success));
    assert!(chosen.takes("review/pr-7", false, DeploymentState::Success));
    assert!(deployment(DeploymentState::Success).chosen(&every(DeploymentAnnounce::Final)));
}

#[test]
fn only_github_and_gitlab_name_a_deployment_event() {
    for (forge, name, deployed) in [
        (Forge::GitHub, "deployment", true),
        (Forge::GitHub, "deployment_status", true),
        (Forge::GitHub, "Deployment Hook", false),
        (Forge::GitLab, "Deployment Hook", true),
        (Forge::GitLab, "deployment", false),
        (Forge::Forgejo, "deployment", false),
        (Forge::Forgejo, "deployment_status", false),
    ] {
        assert_eq!(of_a_deployment(forge, name), deployed, "{forge:?} {name}");
    }
    assert_eq!(hooked_what(Forge::GitLab), "GitLab's deployment hook");
}
