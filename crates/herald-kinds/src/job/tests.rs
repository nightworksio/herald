use super::*;

const PULLS: Entry = Entry::read(JobPermission::PullRequests);
const ISSUES: Entry = Entry::read(JobPermission::Issues);

#[test]
fn each_key_is_written_as_a_workflow_s_permissions_write_it() {
    let keys: Vec<&str> = [
        JobPermission::Actions,
        JobPermission::Checks,
        JobPermission::Contents,
        JobPermission::IdToken,
        JobPermission::Issues,
        JobPermission::Packages,
        JobPermission::PullRequests,
        JobPermission::SecurityEvents,
        JobPermission::Statuses,
        JobPermission::VulnerabilityAlerts,
    ]
    .into_iter()
    .map(JobPermission::key)
    .collect();
    assert_eq!(
        keys,
        [
            "actions",
            "checks",
            "contents",
            "id-token",
            "issues",
            "packages",
            "pull-requests",
            "security-events",
            "statuses",
            "vulnerability-alerts",
        ]
    );
    assert_eq!(
        Entry::write(JobPermission::IdToken).to_string(),
        "id-token: write"
    );
    assert_eq!(
        Entry::read(JobPermission::VulnerabilityAlerts).to_string(),
        "vulnerability-alerts: read"
    );
}

#[test]
fn a_write_grants_a_read_of_its_key_and_nothing_of_another() {
    let write = Entry::write(JobPermission::PullRequests);
    assert!(PULLS.granted_by(&write));
    assert!(PULLS.granted_by(&PULLS));
    assert!(!write.granted_by(&PULLS));
    assert!(!ISSUES.granted_by(&write));
}

#[test]
fn a_grant_says_its_entries_or_why_none_grants_it() {
    assert_eq!(Grant::Entries(&[]).to_string(), "no entry");
    assert_eq!(
        Grant::Entries(&[PULLS, ISSUES]).to_string(),
        "`pull-requests: read` and `issues: read`"
    );
    assert_eq!(
        Grant::Any(&[ISSUES, PULLS]).to_string(),
        "`issues: read` or `pull-requests: read`"
    );
    assert_eq!(Grant::Cannot("why").to_string(), "none grants it: why");
    assert_eq!(Grant::Unnamed("why").to_string(), "none named: why");
}

#[test]
fn a_job_says_whose_credential_its_grant_is_for() {
    let grant = Grant::Entries(&[PULLS]);
    assert_eq!(Job::Apart.to_string(), "never the job's token");
    assert_eq!(Job::Apart.grant(), None);
    assert_eq!(Job::Token(grant).to_string(), "`pull-requests: read`");
    assert_eq!(Job::Itself(grant).to_string(), "`pull-requests: read`");
    assert_eq!(
        Job::Write(grant).to_string(),
        "with `write`: `pull-requests: read`"
    );
    assert_eq!(Job::Write(grant).grant(), Some(&grant));
}
