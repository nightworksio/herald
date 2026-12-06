//! AWS Lambda: the release's aarch64 Linux binary deployed by SAM with the
//! release's template as a stack of the check's own, its package in an S3
//! bucket and its records in a `DynamoDB` table the check makes, asked
//! whether it is up and, where Discord's credentials are given, to announce
//! an app event; the stack, the bucket and the table are deleted after.

use std::path::Path;

use serde_json::json;

use crate::check::{Check, Failure, cleaned, ensure};
use crate::env::{Env, Secret};
use crate::events::Stamp;
use crate::hosts::{
    self, AWS_ACCESS_KEY_ID, AWS_REGION, AWS_SECRET_ACCESS_KEY, Announcing, Aws, Tree,
};
use crate::services::discord::{CHANNEL, TOKEN};

/// The variable naming the release's herald binary for
/// `aarch64-unknown-linux-musl`.
pub(crate) const BINARY: &str = "HERALD_LIVE_LAMBDA_BIN";

/// The query reading the function's URL from the stack's outputs, where
/// the template names it `Url`.
const URL: &str = "Stacks[0].Outputs[?OutputKey=='Url'].OutputValue";
/// What `CloudFormation` says of a stack it no longer has.
const NO_STACK: &str = "does not exist";

pub(crate) const CHECKS: &[Check] = &[
    Check {
        name: "lambda::a_deployed_function_answers",
        needs: &[AWS_ACCESS_KEY_ID, AWS_SECRET_ACCESS_KEY, AWS_REGION],
        run: answers,
    },
    Check {
        name: "lambda::a_deployed_function_announces_an_app_event",
        needs: &[
            AWS_ACCESS_KEY_ID,
            AWS_SECRET_ACCESS_KEY,
            AWS_REGION,
            TOKEN,
            CHANNEL,
        ],
        run: announces,
    },
];

fn answers(env: &Env) -> Result<(), Failure> {
    deployed(env, None)
}

fn announces(env: &Env) -> Result<(), Failure> {
    deployed(env, Some(&Announcing::of(env)?))
}

/// The tree's `lambda/` with the binary and a config keeping records in the
/// table `name`, deployed as the stack `name` from the bucket `name`, checked
/// to serve as `announcing` asks; the stack, the bucket and the table are
/// deleted after whatever the check found.
fn deployed(env: &Env, announcing: Option<&Announcing>) -> Result<(), Failure> {
    let aws = Aws::of(env)?;
    let name = hosts::name(&Stamp::new());
    let tree = Tree::of(env)?;
    let lambda = tree.join("lambda");
    let binary = env.var(BINARY).map_err(|_| {
        Failure::new(format!(
            "{BINARY} names no herald binary; set it to the release's aarch64-unknown-linux-musl binary"
        ))
    })?;
    std::fs::copy(binary, lambda.join("herald"))
        .map_err(|error| Failure::new(format!("{binary} could not be copied: {error}")))?;
    std::fs::write(
        lambda.join("herald.toml"),
        hosts::configured(&hosts::dynamodb(&name, None), announcing),
    )
    .map_err(|error| Failure::new(format!("lambda/herald.toml could not be written: {error}")))?;
    hosts::tabled(&aws, &name, || {
        bucketed(&aws, &name, || {
            stacked(&aws, &lambda, &name, |base| {
                if let Some(announcing) = announcing {
                    handed(&aws, &name, &announcing.discord)?;
                }
                hosts::serves(env, base, announcing)
            })
        })
    })
}

/// What `check` finds with an S3 bucket `name` of the check's own, deleted
/// with what it holds after whatever `check` found.
fn bucketed(
    aws: &Aws,
    name: &str,
    check: impl FnOnce() -> Result<(), Failure>,
) -> Result<(), Failure> {
    let bucket = format!("s3://{name}");
    let made = aws
        .cli(&["s3", "mb", &bucket])
        .and_then(|ran| ran.succeeded("aws s3 mb"));
    cleaned(made.and_then(|_| check()), || {
        let deleted = aws
            .cli(&["s3", "rb", &bucket, "--force"])
            .and_then(|ran| ran.succeeded("aws s3 rb"))
            .map(drop);
        hosts::removed(&format!("the S3 bucket {name}"), deleted, || {
            Ok(!aws
                .cli(&["s3api", "wait", "bucket-not-exists", "--bucket", name])?
                .passed())
        })
    })
}

/// What `check` finds with the stack `name` deployed by SAM from
/// `directory`, its package put in the bucket `name` and its table `name`,
/// given the function's URL; the stack is deleted after whatever `check`
/// found.
fn stacked(
    aws: &Aws,
    directory: &Path,
    name: &str,
    check: impl FnOnce(&str) -> Result<(), Failure>,
) -> Result<(), Failure> {
    let table = format!("Table={name}");
    let deployed = aws
        .sam(
            directory,
            &[
                "deploy",
                "--template-file",
                "template.yaml",
                "--stack-name",
                name,
                "--s3-bucket",
                name,
                "--capabilities",
                "CAPABILITY_IAM",
                "--parameter-overrides",
                &table,
                "--no-confirm-changeset",
                "--no-fail-on-empty-changeset",
            ],
        )
        .and_then(|ran| ran.succeeded("sam deploy"));
    let checked = deployed.and_then(|_| {
        let url = aws
            .cli(&[
                "cloudformation",
                "describe-stacks",
                "--stack-name",
                name,
                "--query",
                URL,
                "--output",
                "text",
            ])?
            .succeeded("aws cloudformation describe-stacks")?
            .out
            .trim()
            .to_owned();
        ensure(url.starts_with("https://"), || {
            format!("the stack {name} names no function URL: {url}")
        })?;
        check(&url)
    });
    cleaned(checked, || {
        let deleted = aws
            .sam(directory, &["delete", "--stack-name", name, "--no-prompts"])
            .and_then(|ran| ran.succeeded("sam delete"))
            .map(drop);
        hosts::removed(&format!("the stack {name}"), deleted, || {
            let described =
                aws.cli(&["cloudformation", "describe-stacks", "--stack-name", name])?;
            if described.passed() {
                return Ok(true);
            }
            ensure(described.err.contains(NO_STACK), || {
                format!(
                    "CloudFormation could not say whether the stack {name} is gone: {}",
                    described.err
                )
            })?;
            Ok(false)
        })
    })
}

/// The function `name` given `secret` in its environment, read from a file
/// of the check's own so it is on no command line, and updated.
fn handed(aws: &Aws, name: &str, secret: &Secret) -> Result<(), Failure> {
    let place = tempfile::tempdir()
        .map_err(|error| Failure::new(format!("no directory could be made: {error}")))?;
    let file = place.path().join("environment.json");
    let environment = json!({ "Variables": { secret.name(): secret.expose() } });
    std::fs::write(&file, environment.to_string()).map_err(|error| {
        Failure::new(format!(
            "the function's environment could not be written: {error}"
        ))
    })?;
    let read = format!("file://{}", file.display());
    aws.cli(&[
        "lambda",
        "update-function-configuration",
        "--function-name",
        name,
        "--environment",
        &read,
        "--query",
        "FunctionName",
        "--output",
        "text",
    ])?
    .succeeded("aws lambda update-function-configuration")?;
    aws.cli(&[
        "lambda",
        "wait",
        "function-updated",
        "--function-name",
        name,
    ])?
    .succeeded("aws lambda wait function-updated")
    .map(drop)
}
