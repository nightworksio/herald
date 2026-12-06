//! The security page `.docs/security.md`: each permission, host and
//! payload each kind declares, each record a store keeps, where secrets are
//! read and the Action's deploy sends its credentials, and what herald never
//! does, each such line held by a named test (ADR-0100).

use std::fmt::Write as _;

use herald_kinds::{Declared, Job, Permit, UNDOCUMENTED};
use herald_records::{RECORDS, Record};

/// What herald never does: each claim, the test that holds it and the file
/// the test is in.
pub const NEVER: &[(&str, &str, &str)] = &[
    (
        "It links no telemetry crate: `deny.toml` bans every crate that reports on the person running it, and CI's `cargo deny` fails on one.",
        "the_supply_chain_bans_every_telemetry_crate",
        "crates/herald-compose/src/security/tests.rs",
    ),
    (
        "It sends no request to a host its config does not reach: each connection reaches its own origins alone.",
        "a_base_connection_reaches_its_own_origin_alone",
        "crates/herald-compose/src/reaching.rs",
    ),
    (
        "A poll reaches its API's origin alone unless its source names more bases.",
        "a_poll_reaches_its_api_s_origin_unless_it_names_more_bases",
        "crates/herald-kinds/src/source/tests.rs",
    ),
    (
        "It writes no secret into a file it writes: an import seals a hook's URL into the forge and keeps it out of `herald.toml`.",
        "a_github_hook_is_written_and_its_url_sealed_into_an_actions_secret_with_a_narrowed_token_revoked_last",
        "crates/herald/src/importing/tests.rs",
    ),
    (
        "The setup wizard writes no credential into the config it writes.",
        "a_slack_webhook_on_github_keeps_its_records_in_the_actions_cache_under_a_key_printed_once",
        "crates/herald/src/tests/init.rs",
    ),
    (
        "It makes no forge write without a `write` credential held apart from the one it reads with.",
        "a_source_holds_its_write_credential_apart_from_its_read_credential",
        "crates/herald-sources-forge/src/rerunner/tests.rs",
    ),
    (
        "A merge queue without a write credential does not start.",
        "a_queue_without_a_method_a_write_credential_a_store_that_keeps_records_or_a_forge_queue_does_not_start",
        "crates/herald-flows/tests/flows/doctor/merging.rs",
    ),
];

/// What the status and store tokens open (ADR-0099, ADR-0119).
const TOKENS: &str = "\n## The status and store tokens\n\n\
     | Token | Sent as | What it opens |\n\
     |-------|---------|---------------|\n\
     | each token whose SHA-256 `[status] tokens` holds, as `herald token status` prints it | `Authorization: Bearer <token>` | `/herald/status.json`, the status page's JSON, and nothing else (ADR-0099) |\n\
     | each token whose SHA-256 `[store] tokens` holds, as `herald token store` prints it, on a `d1` or `durable-object` store | `Authorization: Bearer <token>` | the Worker's `/herald/store`, where it runs the statements herald keeps its records with: whoever holds one reads and writes every record above, sealed ones as sealed, as a run of herald does, and reaches what `herald queue`, `herald status`, `herald rerun --apply` and `herald peer log` reach; with none, the Worker serves no store endpoint (ADR-0119) |\n";
/// Where a secret is read, and where each credential the Action's deploy
/// takes goes: each claim, the test that holds it and the file the test is
/// in.
pub const SECRETS: &[(&str, &str, &str)] = &[
    (
        "`herald lambda` reads its secrets from the one AWS Secrets Manager secret `HERALD_SECRETS_ARN` names, once, before its first invocation, with the function's own role (ADR-0135).",
        "a_secret_held_in_secrets_manager_is_read_once_with_the_role_and_verifies_a_webhook",
        "crates/herald/src/tests/lambda.rs",
    ),
    (
        "`herald doctor --online` reads that secret where `HERALD_SECRETS_ARN` names one, with the AWS credentials in its own environment; offline, it does not read it.",
        "online_doctor_reads_the_secrets_the_secret_herald_secrets_arn_names_holds",
        "crates/herald/src/tests/doctoring.rs",
    ),
    (
        "The shipped Lambda template lets the function's role read that one secret and no other.",
        "the_shipped_function_may_read_the_one_secret_its_stack_names",
        "crates/herald/src/tests/lambda.rs",
    ),
    (
        "A secret that secret holds and that is also given another way is refused as given twice, naming it alone.",
        "a_secret_a_store_holds_is_read_and_one_also_given_another_way_clashes",
        "crates/herald-environment/src/lib.rs",
    ),
    (
        "The Action's deploy hands `cloudflare-api-token` and `cloudflare-account-id` to wrangler alone, as `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID`, and its `token` to `gh` alone; herald and npm hold none of them (ADR-0136).",
        "test_a_worker_is_deployed_by_wrangler_with_the_cloudflare_credentials_alone",
        ".github/scripts/test_action_deploy.py",
    ),
    (
        "The Action's deploy hands `deno-token` and `deno-app` to its Deno Deploy client alone.",
        "test_the_deno_token_is_sent_to_deno_deploy_alone",
        ".github/scripts/test_action_deploy.py",
    ),
    (
        "That client sends `deno-token` to `api.deno.com` alone, as the bearer of each request.",
        "test_each_file_is_deployed_to_api_deno_com_alone_with_the_token_as_bearer",
        ".github/scripts/test_action_deno.py",
    ),
    (
        "The Action deploys an archive only once it matches the release's `SHA256SUMS` and its attestation names herald's release-build workflow at the release's tag.",
        "test_an_archive_whose_attestation_fails_is_not_deployed",
        ".github/scripts/test_action_deploy.py",
    ),
    (
        "The Action's deploy replaces none of the archive's files with the operator's but `worker/wrangler.toml` and `worker/files.mjs`.",
        "test_a_tree_replaces_none_of_the_archive_s_files_but_the_operator_s_own",
        ".github/scripts/test_action_deploy.py",
    ),
    (
        "The Action deploys nothing in a job a `pull_request` or `pull_request_target` event starts.",
        "test_a_deploy_is_refused_in_a_job_a_pull_request_event_starts",
        ".github/scripts/test_action.py",
    ),
];

/// The page.
#[must_use]
pub fn security() -> String {
    let kinds = crate::kinds();
    let mut page = String::from(
        "# Security\n\n\
         <!-- Generated by `cargo run -p herald-compose --example security > .docs/security.md`; do not edit by hand. -->\n\n\
         What herald may do at each platform, where it goes, what it sends and what it keeps, read from the tables each kind declares and the record catalogue (ADR-0100). `herald doctor --permissions` says the same for one config alone.\n\n\
         A permission is needed where its condition holds, read from the destination's, source's or store's table and from each route to it; for a source also from each view naming it that a report or a rule watches (`view.<key>`), each rule watching such a view (`rule.<key>`) and each merge queue merging in it (`merge_queue.<key>`). A condition no config decides is said as \"depends on\" and counted as needed.\n\n\
         Where a GitHub Actions job's own token, `GITHUB_TOKEN`, can make a kind's requests, its GitHub Actions column names the entries of the workflow's `permissions:` that grant it, where the job itself makes the requests, where the source's or the store's `token` names the secret `GITHUB_TOKEN`, or, said \"with `write`\", where its `write` credential or its merge queue's names it. `herald doctor --permissions --for actions` prints the block one config needs.\n",
    );
    page.push_str("\n## Destinations\n");
    for declared in kinds.destinations_declared() {
        page.push_str(&kind(&declared));
    }
    page.push_str("\n## Sources\n");
    for declared in kinds.sources_declared() {
        page.push_str(&kind(&declared));
    }
    page.push_str("\n## Stores\n\nWhat each kind of `[store]` may do at its platform to keep herald's records.\n");
    for declared in kinds.stores_declared() {
        page.push_str(&kind(&declared));
    }
    page.push_str("\n## Records\n\nWhat each store that keeps records holds. A store with a `key` seals every record it keeps.\n");
    for record in RECORDS {
        page.push_str(&kept(record));
    }
    page.push_str(TOKENS);
    page.push_str("\n## Secrets and the Action's deploy\n\nWhere a secret is read, and where each credential the Action's deploy takes goes. Each line is held by the named test.\n\n");
    page.push_str(&held(SECRETS));
    page.push_str("\n## What herald never does\n\nEach line is held by the named test.\n\n");
    page.push_str(&held(NEVER));
    page
}

/// `claims`, each a line naming the test that holds it and its file.
fn held(claims: &[(&str, &str, &str)]) -> String {
    claims
        .iter()
        .fold(String::new(), |mut lines, (claim, test, file)| {
            let _ = writeln!(lines, "- {claim} (`{test}`, {file})");
            lines
        })
}

/// The section of the kind `declared` names.
fn kind(declared: &Declared) -> String {
    let mut section = format!("\n### `{}`\n", declared.kind);
    if declared.permits.is_empty() {
        section.push_str("\nIt uses no permission at a platform.\n");
    } else if declared
        .permits
        .iter()
        .all(|permit| permit.job == Job::Apart)
    {
        section
            .push_str("\n| What | Permission | When | Why |\n|------|------------|------|-----|\n");
        for permit in declared.permits {
            section.push_str(&row(permit, false));
        }
    } else {
        section.push_str(
            "\n| What | Permission | GitHub Actions | When | Why |\n|------|------------|----------------|------|-----|\n",
        );
        for permit in declared.permits {
            section.push_str(&row(permit, true));
        }
    }
    if declared.hosts.is_empty() {
        section.push_str("\nIt calls no host.\n");
    } else {
        section.push_str("\nIt calls:\n\n");
    }
    for host in declared.hosts {
        let origin = if host.origin.contains('`') {
            host.origin.to_owned()
        } else {
            format!("`{}`", host.origin)
        };
        let _ = writeln!(section, "- {origin}, {}", host.when);
    }
    if !declared.carries.is_empty() {
        section.push_str("\nIts requests carry:\n\n");
    }
    for carried in declared.carries {
        let _ = writeln!(section, "- {carried}");
    }
    section
}

/// The row saying `permit`, its documentation linked, with what a GitHub
/// Actions job's `permissions:` grants its own token for it where `job`.
fn row(permit: &Permit, job: bool) -> String {
    let permission = match permit.platform_permission {
        [] => "none beyond the credential".to_owned(),
        named => named.join(", or "),
    };
    let documented: Vec<String> = permit
        .documented
        .iter()
        .enumerate()
        .map(|(at, page)| format!("[{}]({page})", at + 1))
        .collect();
    let why = if documented.is_empty() {
        permit.why.to_owned()
    } else {
        format!("{} {}", permit.why, documented.join(" "))
    };
    let undocumented = if permit.platform_permission == [UNDOCUMENTED] {
        " The platform documents none, so it may need a permission herald cannot name."
    } else {
        ""
    };
    let actions = if job {
        format!(" {} |", cell(&permit.job.to_string()))
    } else {
        String::new()
    };
    format!(
        "| {} | {} |{actions} {} | {}{} |\n",
        cell(permit.feature),
        cell(&permission),
        cell(&permit.when.to_string()),
        cell(&why),
        undocumented
    )
}

/// `text` as a table cell holds it.
fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

/// The section saying `record`.
fn kept(record: &Record) -> String {
    let mut section = format!("\n### {}\n\n", record.held.what());
    for fields in record.records {
        let _ = writeln!(section, "- `{}`: {}", fields.name, fields.fields.join(", "));
    }
    let _ = match record.switch() {
        Some(switch) => writeln!(
            section,
            "\nKept only where `[store] keeps` names \"{}\".",
            switch.name()
        ),
        None => writeln!(section, "\nKept by every store that keeps records."),
    };
    let _ = match record.kept {
        [] => writeln!(section, "No setting bounds how long it is kept."),
        bounds => writeln!(section, "Kept for: {}.", bounds.join("; ")),
    };
    if !record.encrypted.is_empty() {
        let _ = writeln!(section, "Encrypted beyond the seal: {}.", record.encrypted);
    }
    if !record.unencrypted.is_empty() {
        let _ = writeln!(
            section,
            "Not encrypted beyond the seal: {}.",
            record.unencrypted
        );
    }
    if !record.noted.is_empty() {
        let _ = writeln!(section, "{}.", record.noted);
    }
    section
}

#[cfg(test)]
mod tests;
