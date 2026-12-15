use super::*;

/// The run's own token, as a workflow names it.
const OWN_TOKEN: &str = "${{ github.token }}";

/// A workflow whose one job `job` holds `steps`, each indented as a step.
fn one_job(job: &str, steps: &str) -> String {
    format!(
        "name: release\non:\n  push:\n    tags: [\"v*\"]\njobs:\n  {job}:\n    runs-on: ubuntu-latest\n    steps:\n{steps}"
    )
}

/// What `text`, the workflow `release.yml`, says on `ci`.
fn judged_one(ci: Ci, text: &str) -> Detected {
    judged(
        ci,
        ci.directory(),
        &[("release.yml".to_owned(), Ok(text.to_owned()))],
    )
}

/// A step `release.yml` makes in job `job` on `line` by `named` with
/// `token`.
fn making(job: &str, line: usize, named: &str, token: Token) -> Making {
    Making {
        file: "release.yml".to_owned(),
        line,
        job: job.to_owned(),
        named: named.to_owned(),
        token,
    }
}

#[test]
fn each_known_step_is_read_with_its_token_and_its_line() {
    let other = |token: &str| Token::Other(token.to_owned());
    let table: Vec<(String, Option<Making>)> = vec![
        (
            one_job(
                "publish",
                "      - uses: actions/checkout@v6\n      - name: Publish the release\n        env:\n          GH_TOKEN: ${{ github.token }}\n          TAG: ${{ github.ref_name }}\n        run: |\n          set -euo pipefail\n          gh release create \"${TAG}\" --repo \"${GITHUB_REPOSITORY}\" --verify-tag \\\n            --title \"${TAG}\"\n",
            ),
            Some(making("publish", 16, "gh release create", Token::Own)),
        ),
        (
            one_job(
                "publish",
                "      - run: gh release create v1 --notes x\n        env:\n          GH_TOKEN: ${{ secrets.RELEASE_PAT }}\n",
            ),
            Some(making(
                "publish",
                9,
                "gh release create",
                other("${{ secrets.RELEASE_PAT }}"),
            )),
        ),
        (
            one_job("publish", "      - run: gh release create v1\n"),
            Some(making(
                "publish",
                9,
                "gh release create",
                other("no GH_TOKEN or GITHUB_TOKEN set"),
            )),
        ),
        (
            format!(
                "on: push\nenv:\n  GITHUB_TOKEN: {OWN_TOKEN}\n{}",
                one_job("ship", "      - run: npx semantic-release\n")
                    .split_once("jobs:")
                    .map(|(_, jobs)| format!("jobs:{jobs}"))
                    .unwrap()
            ),
            Some(making("ship", 8, "semantic-release", Token::Own)),
        ),
        (
            one_job(
                "release",
                "      - uses: softprops/action-gh-release@v2\n        with:\n          files: dist/*\n",
            ),
            Some(making(
                "release",
                9,
                "softprops/action-gh-release",
                Token::Own,
            )),
        ),
        (
            one_job(
                "release",
                "      - uses: ncipollo/release-action@v1\n        with:\n          token: ${{ steps.app.outputs.token }}\n",
            ),
            Some(making(
                "release",
                9,
                "ncipollo/release-action",
                other("${{ steps.app.outputs.token }}"),
            )),
        ),
        (
            one_job(
                "release",
                "      - uses: actions/github-script@v8\n        with:\n          script: |\n            await github.rest.repos.createRelease({ owner, repo, tag_name })\n",
            ),
            Some(making("release", 9, "actions/github-script", Token::Own)),
        ),
        (
            one_job(
                "release",
                "      - uses: actions/github-script@v8\n        with:\n          script: core.info('hello')\n",
            ),
            None,
        ),
        (
            one_job(
                "release",
                "      - uses: actions/create-release@v1\n        env:\n          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n",
            ),
            Some(making("release", 9, "actions/create-release", Token::Own)),
        ),
        (
            one_job(
                "release",
                "      - uses: goreleaser/goreleaser-action@v6\n        with:\n          args: release --clean\n        env:\n          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n",
            ),
            Some(making(
                "release",
                9,
                "goreleaser/goreleaser-action",
                Token::Own,
            )),
        ),
        (
            one_job(
                "build",
                "      - uses: goreleaser/goreleaser-action@v6\n        with:\n          args: build --snapshot\n",
            ),
            None,
        ),
        (
            one_job(
                "release",
                "      - uses: googleapis/release-please-action@v4\n",
            ),
            Some(making(
                "release",
                9,
                "googleapis/release-please-action",
                Token::Own,
            )),
        ),
        (
            one_job(
                "release",
                "      - env:\n          GH_TOKEN: ${{ github.token }}\n        run: |\n          gh api --method POST \"repos/${GITHUB_REPOSITORY}/releases\" -f tag_name=v1\n",
            ),
            Some(making("release", 12, "gh api", Token::Own)),
        ),
        (
            one_job(
                "release",
                "      - env:\n          GH_TOKEN: ${{ github.token }}\n        run: |\n\n          echo making\n          gh release create v1\n",
            ),
            Some(making("release", 14, "gh release create", Token::Own)),
        ),
        (
            one_job(
                "release",
                "      - env:\n          GH_TOKEN: ${{ github.token }}\n        run: gh api \"repos/${GITHUB_REPOSITORY}/releases\" --jq '.[0].tag_name'\n",
            ),
            None,
        ),
        (
            one_job(
                "release",
                "      - run: >-\n          curl -X POST -H \"Authorization: Bearer ${{ secrets.GITHUB_TOKEN }}\"\n          https://api.github.com/repos/o/r/releases -d '{}'\n",
            ),
            Some(making("release", 10, "curl", Token::Own)),
        ),
        (
            one_job(
                "release",
                "      - env:\n          TOKEN: ${{ secrets.BOT }}\n        run: |\n          curl -sf -X POST -H \"Authorization: token $TOKEN\" \"$API/releases\" -d @body.json\n",
            ),
            Some(making("release", 12, "curl", other("${{ secrets.BOT }}"))),
        ),
        (
            one_job(
                "release",
                "      - run: gh api --method GET repos/o/r/releases -f per_page=1\n",
            ),
            None,
        ),
        (
            one_job(
                "release",
                "      - env:\n          TOKEN: ${{ github.token }}\n        run: |\n          curl -H \"Authorization: token $TOKEN\" --data=@body.json https://api.github.com/repos/o/r/releases\n",
            ),
            Some(making("release", 12, "curl", Token::Own)),
        ),
        (
            one_job(
                "release",
                "      - run: curl --request=POST https://api.github.com/repos/o/r/releases\n",
            ),
            Some(making(
                "release",
                9,
                "curl",
                other("no token init can read"),
            )),
        ),
        (
            one_job(
                "release",
                "      - uses: actions/checkout@v6\n      - run: cargo test\n",
            ),
            None,
        ),
    ];
    for (text, expected) in table {
        let found = made("release.yml", &text).unwrap();
        assert_eq!(found.first(), expected.as_ref(), "{text}");
    }
}

#[test]
fn a_secret_s_name_alike_the_run_s_own_token_is_another_and_a_value_is_never_said() {
    assert_eq!(classified("${{ secrets.GITHUB_TOKEN }}"), Token::Own);
    assert_eq!(classified("${{ secrets.github_token }}"), Token::Own);
    assert_eq!(classified("${{github.token}}"), Token::Own);
    assert_eq!(
        classified("${{ secrets.GITHUB_TOKEN_PAT }}"),
        Token::Other("${{ secrets.GITHUB_TOKEN_PAT }}".to_owned())
    );
    assert_eq!(
        classified("ghp_written_into_the_file"),
        Token::Other("a value written in the workflow".to_owned())
    );
    assert_eq!(
        classified("ghp_${{ secrets.SUFFIX }}"),
        Token::Other("a value written in the workflow".to_owned())
    );
}

#[test]
fn an_action_is_named_by_itself_or_by_its_url() {
    assert_eq!(
        action_named("https://code.forgejo.org/actions/forgejo-release@v2"),
        "actions/forgejo-release"
    );
    assert_eq!(
        action_named("SoftProps/Action-GH-Release@abc"),
        "softprops/action-gh-release"
    );
}

#[test]
fn the_run_s_own_token_wins_over_a_doubt_and_an_unread_file_is_a_doubt() {
    let own = one_job(
        "publish",
        "      - run: gh release create v1\n        env:\n          GH_TOKEN: ${{ github.token }}\n",
    );
    let other = one_job(
        "publish",
        "      - run: gh release create v1\n        env:\n          GH_TOKEN: ${{ secrets.PAT }}\n",
    );
    let files = |first: &str, second: &str| {
        vec![
            ("a.yml".to_owned(), Ok(first.to_owned())),
            ("b.yml".to_owned(), Ok(second.to_owned())),
        ]
    };
    let dir = Ci::Actions.directory();
    assert!(matches!(
        judged(Ci::Actions, dir, &files(&other, &own)),
        Detected::Own(Making { ref file, .. }) if file == "b.yml"
    ));
    assert_eq!(
        judged(Ci::Actions, dir, &files(&other, "on: push\n")),
        Detected::Unsure {
            making: Some(Making {
                file: "a.yml".to_owned(),
                line: 9,
                job: "publish".to_owned(),
                named: "gh release create".to_owned(),
                token: Token::Other("${{ secrets.PAT }}".to_owned()),
            }),
            why: ".github/workflows/a.yml:9 makes a release (gh release create) with ${{ secrets.PAT }}, a token init cannot classify".to_owned(),
        }
    );
    let unread = vec![
        ("a.yml".to_owned(), Err("which is not UTF-8".to_owned())),
        ("b.yml".to_owned(), Ok("on: push\n".to_owned())),
    ];
    assert_eq!(
        judged(Ci::Actions, dir, &unread),
        Detected::Unsure {
            making: None,
            why: ".github/workflows/a.yml is not read, which is not UTF-8, so it is not known whether it makes a release".to_owned(),
        }
    );
    assert_eq!(
        judged(Ci::Actions, dir, &files("on: push\n", "")),
        Detected::Unmade
    );
    let refused = vec![("a.yml".to_owned(), Ok("jobs: [\n".to_owned()))];
    let Detected::Unsure { making: None, why } = judged(Ci::Actions, dir, &refused) else {
        panic!("not a doubt");
    };
    assert!(
        why.starts_with(".github/workflows/a.yml is not read, which is not YAML ("),
        "{why}"
    );
}

#[test]
fn a_workflow_shaped_otherwise_than_one_is_read_as_making_none() {
    for text in [
        "on: push\njobs: [publish]\n",
        "on: push\njobs:\n  publish:\n    steps: none\n",
        "on: push\njobs:\n  publish:\n    steps:\n      - uses:\n          name: softprops/action-gh-release\n",
    ] {
        assert_eq!(judged_one(Ci::Actions, text), Detected::Unmade, "{text}");
    }
}

#[test]
fn a_command_continued_past_the_run_s_end_is_read_to_it() {
    let text = one_job(
        "publish",
        "      - env:\n          GH_TOKEN: ${{ github.token }}\n        run: |\n          gh release create v1 \\\n",
    );
    assert_eq!(
        judged_one(Ci::Actions, &text),
        Detected::Own(making("publish", 12, "gh release create", Token::Own))
    );
}

#[test]
fn on_forgejo_any_release_a_workflow_makes_is_a_doubt() {
    let text = one_job(
        "release",
        "      - uses: actions/forgejo-release@v2\n        with:\n          direction: upload\n",
    );
    let Detected::Unsure { making, why } = judged_one(Ci::ForgejoActions, &text) else {
        panic!("not a doubt");
    };
    assert_eq!(making.map(|making| making.line), Some(9));
    assert_eq!(
        why,
        ".forgejo/workflows/release.yml:9 makes a release (actions/forgejo-release) with the run's own token, and Forgejo documents no rule on whether a release a workflow makes starts another"
    );
    assert!(matches!(judged_one(Ci::Actions, &text), Detected::Own(_)));
}

#[test]
fn an_anchor_s_step_is_read_where_its_alias_stands() {
    let text = "on: push\njobs:\n  a:\n    steps:\n      - &publish\n        run: gh release create v1\n        env:\n          GH_TOKEN: ${{ github.token }}\n  b:\n    steps:\n      - *publish\n";
    let found = made("release.yml", text).unwrap();
    assert_eq!(
        found
            .iter()
            .map(|making| making.job.as_str())
            .collect::<Vec<_>>(),
        ["a", "b"]
    );
}

#[test]
fn each_ref_a_step_names_the_action_at_is_read_once_in_order() {
    let first = one_job(
        "announce",
        "      - uses: actions/checkout@v5\n      - uses: NightWorksIO/Herald@0123456789abcdef0123456789abcdef01234567 # v0.1.0\n      - uses: nightworksio/herald@v0.1.0\n",
    );
    let second = one_job(
        "again",
        "      - uses: https://github.com/nightworksio/herald@v0.1.0\n      - uses: nightworksio/herald-other@v1\n      - uses: nightworksio/herald\n",
    );
    let files = [
        ("a.yml".to_owned(), Ok(first)),
        ("b.yml".to_owned(), Err("it could not be read".to_owned())),
        ("c.yml".to_owned(), Ok(second)),
        ("d.yml".to_owned(), Ok("jobs: [".to_owned())),
        ("e.yml".to_owned(), Ok(String::new())),
    ];
    assert_eq!(
        pins(&files, "nightworksio/herald"),
        ["0123456789abcdef0123456789abcdef01234567", "v0.1.0"]
    );
    assert_eq!(
        pins(&files[1..2], "nightworksio/herald"),
        Vec::<String>::new()
    );
}
