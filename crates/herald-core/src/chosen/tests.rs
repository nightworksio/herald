use super::*;

fn globs(written: &[&str]) -> Vec<Glob> {
    written
        .iter()
        .map(|glob| Glob::new(glob).unwrap())
        .collect()
}

const WORKFLOWS: [&str; 5] = ["CI", "ci-nightly", "CodeQL", "stale", "release"];

fn taken(chosen: &Chosen<Glob>) -> Vec<&'static str> {
    WORKFLOWS
        .into_iter()
        .filter(|workflow| chosen.takes(workflow))
        .collect()
}

#[test]
fn a_name_is_taken_where_any_taken_matches_and_no_not_does() {
    assert_eq!(taken(&Chosen::default()), WORKFLOWS);
    assert!(Chosen::<Glob>::default().is_everything());
    let ci = Chosen {
        taken: globs(&["ci*", "release"]),
        not: Vec::new(),
    };
    assert_eq!(taken(&ci), ["CI", "ci-nightly", "release"]);
    let but = Chosen {
        taken: Vec::new(),
        not: globs(&["codeql", "stale"]),
    };
    assert_eq!(taken(&but), ["CI", "ci-nightly", "release"]);
    assert!(!but.is_everything());
    let both = Chosen {
        taken: globs(&["ci*"]),
        not: globs(&["*-nightly"]),
    };
    assert_eq!(taken(&both), ["CI"]);
}
