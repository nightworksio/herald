use super::*;

#[test]
fn a_test_message_is_named_by_its_link_else_by_its_id() {
    let facts = |message: Option<&str>, permalink: Option<&str>| Facts {
        message: message.map(ToOwned::to_owned),
        thread: None,
        permalink: permalink.map(ToOwned::to_owned),
    };
    assert_eq!(
        at(Some(&facts(Some("1"), Some("https://chat.example/p/1")))),
        ": https://chat.example/p/1"
    );
    assert_eq!(
        at(Some(&facts(Some("1"), Some("javascript:alert(1)")))),
        " as message 1, its destination answering no link"
    );
    assert_eq!(
        at(Some(&facts(Some("1"), None))),
        " as message 1, its destination answering no link"
    );
    assert_eq!(
        at(Some(&facts(None, None))),
        ", its destination answering no link or id"
    );
    assert_eq!(at(None), ", its destination answering no link or id");
}

#[test]
fn a_gap_note_and_mistake_name_the_key_a_stand_in_holds_in_text_and_json() {
    let text = "version = 1\n[store]\nkind = \"sqlite\"\n[github_apps.herald]\nclient_id = \"<the App's client id>\"\nprivate_key = { secret = \"HERALD_APP_KEY\" }\n";
    let config = crate::loaded("herald.toml", text, &BTreeMap::new()).unwrap();
    let stand_in = config.unfilled[0].stand_in.clone().unwrap();
    let findings = Findings {
        gaps: vec![Gap {
            feature: format!("signing in through the GitHub App {stand_in}"),
            key: "github_apps.herald".to_owned(),
            why: format!("{stand_in} is installed on no account"),
            first_layer: None,
        }],
        notes: vec![format!("The App {stand_in} reads the repository.")],
        mistakes: vec![format!("The App {stand_in} is refused.")],
        unfilled: vec!["the line still to fill".to_owned()],
    };
    let shown = unstood(&config, findings);
    let app = "github_apps.herald.client_id, still to fill";
    let asked = |format| DoctorArgs {
        layer: Layer(Hosting::Actions),
        format,
        online: false,
        post: false,
        permissions: false,
        strict: false,
        job: None,
    };
    let mut out = Vec::new();
    printed("herald.toml", asked(Format::Text), (&shown, None), &mut out);
    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!(
            "herald.toml reads, its names resolve and its templates render.\nThe App {app} reads the repository.\nsigning in through the GitHub App {app}, which github_apps.herald asks for, cannot be served: {app} is installed on no account.\nthe line still to fill\nThe App {app} is refused.\n"
        )
    );
    let mut out = Vec::new();
    printed("herald.toml", asked(Format::Json), (&shown, None), &mut out);
    let report: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(report["version"], 1);
    assert_eq!(report["name"], "herald doctor");
    assert_eq!(report["status"], "fail");
    let checks: Vec<(&str, &str, &str)> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|check| {
            (
                check["id"].as_str().unwrap_or_default(),
                check["status"].as_str().unwrap_or_default(),
                check["what"].as_str().unwrap_or_default(),
            )
        })
        .collect();
    let gap = format!(
        "signing in through the GitHub App {app}, which github_apps.herald asks for, cannot be served: {app} is installed on no account."
    );
    let note = format!("The App {app} reads the repository.");
    let mistake = format!("The App {app} is refused.");
    assert_eq!(
        checks,
        [
            ("note", "warn", note.as_str()),
            ("gap", "fail", gap.as_str()),
            ("unfilled", "warn", "the line still to fill"),
            ("mistake", "fail", mistake.as_str()),
        ]
    );
    let extension = &report["extension"];
    assert_eq!(extension["layer"], "actions");
    assert_eq!(extension["online"], false);
    assert_eq!(
        extension["gaps"][0]["feature"],
        format!("signing in through the GitHub App {app}")
    );
    assert_eq!(
        extension["gaps"][0]["why"],
        format!("{app} is installed on no account")
    );
    assert_eq!(extension["gaps"][0]["key"], "github_apps.herald");
    assert_eq!(extension["federation"], serde_json::Value::Null);
    let strict = DoctorArgs {
        strict: true,
        ..asked(Format::Json)
    };
    let unfilled = reported(strict, (&shown, None));
    assert!(
        unfilled
            .checks()
            .iter()
            .any(|check| check.id() == "unfilled" && check.finding().status() == Status::Fail)
    );
}

#[test]
fn each_check_is_titled_for_what_it_says() {
    assert_eq!(
        [
            Said::Note,
            Said::Gap,
            Said::Unfilled,
            Said::Mistake,
            Said::Unwritten
        ]
        .map(Said::title),
        [
            "What holds, at a cost worth knowing",
            "A feature the layer cannot serve",
            "A value still to fill",
            "What no run gets past",
            "herald's own section of the report",
        ]
    );
}

#[test]
fn a_section_that_is_no_json_object_is_a_failing_check_and_no_extension() {
    let mut report = Report::new(DOCTOR);
    extended(&mut report, "[]");
    let json: serde_json::Value = serde_json::from_str(&report.json().to_string()).unwrap();
    assert_eq!(json["status"], "fail");
    assert_eq!(json["checks"][0]["id"], "extension");
    assert!(json["extension"].is_null(), "{json}");
}

#[test]
fn each_first_layer_is_named_in_json_as_its_tier_is() {
    for tier in [Tier::Actions, Tier::Serverless, Tier::Container] {
        assert_eq!(
            serde_json::to_value(FirstLayer::from(tier)).unwrap(),
            tier.name()
        );
    }
}
