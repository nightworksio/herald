use super::*;

#[test]
fn every_tag_of_an_image_one_poll_lists_is_remembered_so_none_is_announced_again() {
    let chosen = SourceOptions {
        package_types: Some(vec!["container".to_owned()]),
        most_packages: std::num::NonZeroUsize::new(1300),
        ..SourceOptions::default()
    };
    let remembered = options(Forge::GitLab, chosen.clone())
        .reading(Forge::GitLab)
        .remembered;
    assert_eq!(remembered, 1300);
    let next = [(
        "Link",
        "<https://forge.example/api/projects/o%2Fr/registry/repositories/3/tags?page=2>; rel=\"next\"",
    )];
    let listing = || {
        let mut answers = vec![
            gitlab_project(),
            ok(
                &json!([{"path": "g/s/r", "location": "registry.gitlab.example/g/s/r", "id": 3, "name": ""}]),
            ),
        ];
        for page in 0..12 {
            let tags: Vec<Value> = (page * 100..(page + 1) * 100)
                .map(|tag| {
                    json!({"path": format!("g/s/r:v{tag}"), "name": format!("v{tag}"), "location": format!("registry.gitlab.example/g/s/r:v{tag}")})
                })
                .collect();
            answers.push(if page < 11 {
                answer(&json!(tags), &next)
            } else {
                ok(&json!(tags))
            });
        }
        answers.push(ok(&json!([])));
        ScriptedHttp::new(answers)
    };
    let first = polled(&releases(Forge::GitLab, chosen.clone()), &listing(), None)
        .unwrap()
        .unwrap();
    assert_eq!((first.events.len(), first.unread.len()), (0, 1200));
    let after = Cursor::default().advanced(&first, remembered);
    assert_eq!(after.seen.len(), 1200);
    let cursor = Cursor {
        seen: after.seen,
        ..polled_packages()
    };
    let http = listing();
    let again = polled(&releases(Forge::GitLab, chosen), &http, Some(&cursor)).unwrap();
    assert!(again.is_none_or(|again| again.events.is_empty() && again.listed.len() == 1200));
    assert!(urls(&http).iter().all(|url| !url.contains("/tags/v")));
}
