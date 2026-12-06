use super::*;

#[test]
fn one_file_is_shown_as_its_text_and_several_each_under_its_path() {
    let file = |path: &str, text: &str| (path.to_owned(), text.to_owned());
    assert_eq!(shown(&[file("a.toml", "a = 1\n")]), "a = 1\n");
    assert_eq!(
        shown(&[file("a.toml", "a = 1\n"), file("b.yml", "b: 2\n")]),
        "==> a.toml <==\na = 1\n\n==> b.yml <==\nb: 2\n"
    );
}

const SENDS: FirstRun = FirstRun {
    kind: "mail",
    described: "mail",
    variants: &[Variant {
        name: "send",
        described: "it sends only",
        reads_back: false,
        asks: &[],
    }],
};

fn unanswered() -> Answers {
    Answers {
        forge: None,
        repository: None,
        api: None,
        chat: None,
        variant: None,
        with: Vec::new(),
        announce: Vec::new(),
        store_token: None,
        runs: None,
        action: None,
        runs_on: None,
        trigger: None,
        host: None,
        yes: true,
        print: false,
    }
}

#[test]
fn a_release_build_pins_its_own_commit_and_release_unless_another_commit_is_given() {
    let released = Released {
        commit: "1f2e3d4c5b6a7980112233445566778899aabbcc",
        tag: "v0.1.0",
    };
    let mut out = Vec::new();
    let mut answers: &[u8] = b"";
    let mut asking = Asking {
        answers: &mut answers,
        out: &mut out,
        yes: true,
    };
    let mut asked = unanswered();
    let taken = pollster::block_on(pinned(Ci::Actions, &asked, Some(released), &mut asking));
    assert_eq!(
        taken,
        Ok(Ran::Workflow {
            ci: Ci::Actions,
            commit: released.commit.to_owned(),
            release: Some("v0.1.0"),
            runner: "ubuntu-latest".to_owned(),
        })
    );
    let other = "0a".repeat(20);
    asked.action = Some(other.clone());
    let taken = pollster::block_on(pinned(Ci::Actions, &asked, Some(released), &mut asking));
    assert_eq!(
        taken,
        Ok(Ran::Workflow {
            ci: Ci::Actions,
            commit: other,
            release: None,
            runner: "ubuntu-latest".to_owned(),
        })
    );
}

#[test]
fn a_way_in_that_cannot_read_its_posts_back_keeps_its_records_in_its_forge_s_own_store() {
    let asked = unanswered();
    let mut out = Vec::new();
    let mut answers: &[u8] = b"";
    let mut asking = Asking {
        answers: &mut answers,
        out: &mut out,
        yes: true,
    };
    let branch = |kind| Kept::Branch {
        kind,
        token: STORE_TOKEN.to_owned(),
    };
    for (forge, store) in [
        (Forge::GitHub, Kept::ActionsCache),
        (Forge::Forgejo, branch("forgejo-branch")),
        (Forge::GitLab, branch("gitlab-branch")),
    ] {
        let taken = pollster::block_on(way_in(&SENDS, forge, &asked, &mut asking));
        assert_eq!(
            taken.map(|(variant, store)| (variant.name, store)),
            Ok(("send", store))
        );
    }
}
