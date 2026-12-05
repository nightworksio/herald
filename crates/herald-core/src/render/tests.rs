use super::*;
use crate::event::tests::{draft, event};
use crate::event::{Draft, Event};

const TITLE: &str = "📦 {{ event.project }} {{ event.attributes.version }}{% if event.attributes.prerelease %} · pre-release{% endif %}";

fn templates(sources: &[(&str, &str)]) -> Templates {
    let lines: Vec<(&str, &str, Form)> = sources
        .iter()
        .map(|&(name, source)| (name, source, Form::Line))
        .collect();
    Templates::compile(&lines, Sandbox::DEFAULT).unwrap()
}

fn markdown(source: &str, event: &Event) -> String {
    let route = RouteId::new("r");
    Templates::compile(&[("t", source, Form::Markdown)], Sandbox::DEFAULT)
        .unwrap()
        .render(
            "t",
            &Context {
                event,
                route: &route,
                herald: "0.1.0",
                group: None,
                view: None,
            },
        )
        .unwrap()
}

fn render(source: &str, event: &Event) -> Result<String, TemplateError> {
    let route = RouteId::new("php-mutation-gate-releases");
    templates(&[("t", source)]).render(
        "t",
        &Context {
            event,
            route: &route,
            herald: "0.1.0",
            group: None,
            view: None,
        },
    )
}

#[test]
fn a_template_renders_the_event_route_and_herald() {
    assert_eq!(
        render(TITLE, &event()).unwrap(),
        "📦 php-mutation-gate v0.1.0"
    );
    assert_eq!(
        render(
            "{{ route }} by herald {{ herald }}: {{ event.links.release }}",
            &event()
        )
        .unwrap(),
        "php-mutation-gate-releases by herald 0.1.0: https://github.com/nightworksio/php-mutation-gate/releases/tag/v0.1.0"
    );
}

#[test]
fn a_prerelease_is_marked_where_the_template_asks() {
    let prerelease = Event::normalise(Draft {
        attributes: crate::versioned("v0.1.0", true),
        ..draft()
    })
    .unwrap();
    assert_eq!(
        render(TITLE, &prerelease).unwrap(),
        "📦 php-mutation-gate v0.1.0 · pre-release"
    );
}

#[test]
fn an_undefined_value_may_be_tested_but_not_printed() {
    assert_eq!(
        render(
            "{% if event.links.changelog %}yes{% else %}no{% endif %}",
            &event()
        )
        .unwrap(),
        "no"
    );
    let error = render("{{ event.release_notes }}", &event()).unwrap_err();
    assert_eq!(error.name, "t");
    assert_eq!(error.reason, "undefined value (in t:1)");
}

#[test]
fn an_undefined_value_is_refused_wherever_it_is_used_as_a_value() {
    let tested = [
        (
            "{% if event.missing is defined %}yes{% else %}no{% endif %}",
            "no",
        ),
        ("{% if not event.missing %}absent{% endif %}", "absent"),
        ("{{ event.missing | default('none') }}", "none"),
    ];
    for (source, expected) in tested {
        assert_eq!(render(source, &event()).unwrap(), expected, "{source}");
    }
    let reasons: Vec<String> = [
        "{{ event.missing }}",
        "{{ event.missing.deeper }}",
        "{% for line in event.missing %}{{ line }}{% endfor %}",
        "{{ event.missing ~ 'x' }}",
        "{{ event.missing | upper }}",
    ]
    .into_iter()
    .map(|refused| render(refused, &event()).unwrap_err().reason)
    .collect();
    assert_eq!(reasons, ["undefined value (in t:1)"; 5]);
}

#[test]
fn a_render_line_is_on_one_line() {
    let route = RouteId::new("r");
    let line = templates(&[(
        "t",
        "  {{ event.project }}\n\n  {{ event.attributes.version }} ",
    )])
    .render_line(
        "t",
        &Context {
            event: &event(),
            route: &route,
            herald: "0.1.0",
            group: None,
            view: None,
        },
    )
    .unwrap();
    assert_eq!(line, "php-mutation-gate v0.1.0");
    let error = templates(&[])
        .render_line(
            "missing",
            &Context {
                event: &event(),
                route: &route,
                herald: "0.1.0",
                group: None,
                view: None,
            },
        )
        .unwrap_err();
    assert_eq!(error.name, "missing");
}

#[test]
fn every_template_that_does_not_compile_is_named() {
    let errors = Templates::compile(
        &[
            ("good", "{{ event.title }}", Form::Line),
            ("bad", "{% if %}", Form::Markdown),
            ("worse", "{{", Form::Line),
        ],
        Sandbox::DEFAULT,
    )
    .unwrap_err();
    let names: Vec<&str> = errors.iter().map(|error| error.name.as_str()).collect();
    assert_eq!(names, ["bad", "worse"]);
    assert_eq!(
        errors.iter().map(ToString::to_string).collect::<Vec<_>>(),
        [
            "template bad: syntax error: unexpected end of block (in bad:1)",
            "template worse: syntax error: unexpected end of input, expected expression (in worse:1)"
        ]
    );
}

#[test]
fn a_template_that_does_not_exist_is_an_error() {
    let route = RouteId::new("r");
    let error = templates(&[])
        .render(
            "missing",
            &Context {
                event: &event(),
                route: &route,
                herald: "0.1.0",
                group: None,
                view: None,
            },
        )
        .unwrap_err();
    assert_eq!(error.name, "missing");
}

#[test]
fn a_template_includes_another_by_name_and_nothing_from_disk() {
    let route = RouteId::new("r");
    let context = Context {
        event: &event(),
        route: &route,
        herald: "0.1.0",
        group: None,
        view: None,
    };
    let set = templates(&[
        ("footer", "— {{ event.project }}"),
        ("body", "{{ event.title }} {% include 'footer' %}"),
    ]);
    assert_eq!(
        set.render("body", &context).unwrap(),
        "php-mutation-gate v0.1.0 — php-mutation-gate"
    );
    let set = templates(&[("body", "{% include '/etc/passwd' %}")]);
    assert_eq!(
        set.render("body", &context).unwrap_err().to_string(),
        "template body: template not found: tried to include non-existing template '/etc/passwd' (in body:1)"
    );
}

#[test]
fn a_template_that_runs_too_long_runs_out_of_fuel() {
    let error = render(
        "{% for a in range(1000) %}{% for b in range(1000) %}{% endfor %}{% endfor %}",
        &event(),
    )
    .unwrap_err();
    assert_eq!(error.reason, "it runs too long: it ran out of fuel");
}

#[test]
fn an_output_past_the_cap_is_refused() {
    let cap = Sandbox::DEFAULT.output;
    let at_cap = format!("{{{{ ' ' * {cap} }}}}");
    assert_eq!(
        render(&at_cap, &event()).map(|output| output.len()),
        Ok(cap)
    );
    let past_cap = format!("{{{{ ' ' * {} }}}}", cap + 1);
    let error = render(&past_cap, &event()).unwrap_err();
    assert_eq!(
        error.reason,
        format!("its output passes the cap of {cap} bytes")
    );
    let looped = "{% for i in range(500) %}{{ ' ' * 1000 }}{% endfor %}";
    assert_eq!(
        render(looped, &event()).unwrap_err().reason,
        format!("its output passes the cap of {cap} bytes")
    );
}

#[test]
fn markup_in_event_text_is_left_to_the_dialect_conversion() {
    let html = Event::normalise(Draft {
        title: "<b>x</b>".to_owned(),
        ..draft()
    })
    .unwrap();
    assert_eq!(render("{{ event.title }}", &html).unwrap(), "<b>x</b>");
}

#[test]
fn a_markdown_template_places_event_text_literally_and_the_body_as_markdown() {
    let hostile = Event::normalise(Draft {
        title: "[click](https://evil.example) *now* @everyone <@&1> #1".to_owned(),
        body: "**bold** [docs](https://example.org)".to_owned(),
        ..draft()
    })
    .unwrap();
    assert_eq!(
        markdown("## {{ event.title }}\n\n{{ event.body }}", &hostile),
        "## \\[click\\]\\(https\\:\\/\\/evil\\.example\\) \\*now\\* \\@everyone \\<\\@\\&1\\> \\#1\n\n**bold** [docs](https://example.org)"
    );
}

#[test]
fn a_markdown_template_prints_numbers_and_absent_values_as_a_line_template_does() {
    let unversioned = Event::normalise(Draft {
        attributes: std::collections::BTreeMap::new(),
        ..draft()
    })
    .unwrap();
    assert_eq!(
        markdown("{{ 1 + 1 }} {{ none }}", &unversioned),
        render("{{ 1 + 1 }} {{ none }}", &unversioned).unwrap()
    );
    assert_eq!(
        Templates::compile(
            &[("t", "{{ event.nope }}", Form::Markdown)],
            Sandbox::DEFAULT
        )
        .unwrap()
        .render(
            "t",
            &Context {
                event: &event(),
                route: &RouteId::new("r"),
                herald: "0.1.0",
                group: None,
                view: None,
            }
        )
        .unwrap_err()
        .to_string(),
        "template t: undefined value (in t:1)"
    );
}

#[test]
fn the_capped_output_holds_what_was_written_and_flushes_nothing() {
    use std::io::Write as _;
    let mut capped = Capped {
        written: Vec::new(),
        passed: false,
        cap: 2,
    };
    assert_eq!(capped.write(b"ab").unwrap(), 2);
    capped.flush().unwrap();
    assert_eq!(
        (capped.written.as_slice(), capped.passed),
        (&b"ab"[..], false)
    );
    assert_eq!(
        capped.write(b"c").unwrap_err().to_string(),
        "the output passes its cap"
    );
    assert_eq!(
        (capped.written.as_slice(), capped.passed),
        (&b"ab"[..], true)
    );
}

#[test]
fn a_template_is_held_to_the_sandbox_it_was_compiled_into() {
    let route = RouteId::new("r");
    let sandbox = Sandbox {
        fuel: 1_000,
        recursion: 2,
        output: 4,
    };
    let templates = Templates::compile(
        &[
            ("short", "abcd", Form::Line),
            ("long", "abcde", Form::Line),
            ("busy", "{% for i in range(500) %}{% endfor %}", Form::Line),
            (
                "deep",
                "{% for a in [1] %}{% for b in [1] %}{% for c in [1] %}x{% endfor %}{% endfor %}{% endfor %}",
                Form::Line,
            ),
        ],
        sandbox,
    )
    .unwrap();
    let event = event();
    let context = Context {
        event: &event,
        route: &route,
        herald: "0.1.0",
        group: None,
        view: None,
    };
    assert_eq!(templates.render("short", &context).as_deref(), Ok("abcd"));
    assert_eq!(
        templates.render("long", &context).unwrap_err().reason,
        "its output passes the cap of 4 bytes"
    );
    assert_eq!(
        templates.render("busy", &context).unwrap_err().reason,
        "it runs too long: it ran out of fuel"
    );
    assert_eq!(
        templates
            .render("deep", &context)
            .map_err(|error| error.reason),
        Err("invalid operation: recursion limit exceeded (in deep:1)".to_owned())
    );
    assert_eq!(
        Sandbox::MOST,
        Sandbox {
            fuel: 400_000,
            recursion: 64,
            output: 1_048_576,
        }
    );
}

#[test]
fn an_attribute_the_event_lacks_is_named_where_the_template_prints_it() {
    let error = render(
        "{{ event.project }}\n{{ event.attributes.region }}",
        &event(),
    )
    .unwrap_err();
    assert_eq!(
        error.reason,
        "it prints event.attributes.region, which release events do not carry"
    );
    let error = render(
        "{{ event.attributes.version }} {{ event.attributes.region_2 }}",
        &event(),
    )
    .unwrap_err();
    assert_eq!(
        error.reason,
        "it prints event.attributes.region_2, which release events do not carry"
    );
    let reasons: Vec<String> = [
        "{{ event.attributes.version }} {{ nothing.here }}",
        "{{ event.attributes.version | nope }}",
    ]
    .into_iter()
    .map(|source| render(source, &event()).unwrap_err().reason)
    .collect();
    assert_eq!(
        reasons,
        [
            "undefined value (in t:1)",
            "unknown filter: filter nope is unknown (in t:1)"
        ]
    );
    assert_eq!(
        render(
            "{% if event.attributes.region %}{{ event.attributes.region }}{% endif %}",
            &event()
        )
        .unwrap(),
        ""
    );
}

#[test]
fn verbatim_templates_render_an_event_s_own_title_and_body_within_the_sandbox() {
    let name = TemplateName::new("plain");
    let route = RouteId::new("r");
    let event = Event::normalise(Draft {
        title: "A *title*".to_owned(),
        body: "Some **text**".to_owned(),
        ..draft()
    })
    .unwrap();
    let context = Context {
        event: &event,
        route: &route,
        herald: "0.1.0",
        group: None,
        view: None,
    };
    let verbatim = Templates::verbatim(&name, Sandbox::DEFAULT);
    assert_eq!(
        verbatim.render(&title_template(&name), &context).unwrap(),
        "A *title*"
    );
    assert_eq!(
        verbatim.render(&body_template(&name), &context).unwrap(),
        "Some **text**"
    );
    let capped = Templates::verbatim(
        &name,
        Sandbox {
            output: 4,
            ..Sandbox::DEFAULT
        },
    );
    assert!(capped.render(&body_template(&name), &context).is_err());
}

fn member() -> Listed {
    Listed {
        id: "42".to_owned(),
        name: "cli".to_owned(),
        path: "group/tools/cli".to_owned(),
        topics: vec!["media".to_owned()],
        properties: std::collections::BTreeMap::from([(
            "team".to_owned(),
            vec!["core".to_owned()],
        )]),
        visibility: crate::Visibility::Internal,
        archived: false,
        fork: false,
        template: false,
        language: None,
        linked: None,
    }
}

#[test]
fn a_project_template_names_a_member_by_its_repository_on_one_line() {
    let named = |source: &str| {
        ProjectName::compile(source, Sandbox::DEFAULT)
            .unwrap()
            .render(&member())
    };
    assert_eq!(
        named("{{ repository.owner }}/{{ repository.name }}\n#{{ repository.id }}"),
        Ok("group/tools/cli #42".to_owned())
    );
    assert_eq!(
        named(
            "{{ repository.path }} {{ repository.visibility }} {{ repository.topics[0] }} {{ repository.properties.team[0] }}"
        ),
        Ok("group/tools/cli internal media core".to_owned())
    );
    assert_eq!(
        named("{{ repository.nothing }}").map_err(|error| error.name),
        Err("project".to_owned())
    );
    assert_eq!(
        named("{% if false %}x{% endif %}  "),
        Err(TemplateError {
            name: "project".to_owned(),
            line: None,
            reason: "it names no project for group/tools/cli".to_owned()
        })
    );
    let long = ProjectName::compile(
        "{{ repository.name }}",
        Sandbox {
            output: 2,
            ..Sandbox::DEFAULT
        },
    )
    .unwrap();
    assert_eq!(
        long.render(&member()).map_err(|error| error.reason),
        Err("its output passes the cap of 2 bytes".to_owned())
    );
    assert_eq!(
        ProjectName::compile("{{ unclosed", Sandbox::DEFAULT)
            .map(|_| ())
            .map_err(|error| error.name),
        Err("project".to_owned())
    );
}

#[test]
fn a_project_template_names_what_it_reads_that_a_repository_does_not_carry() {
    let unknown = |source: &str| {
        ProjectName::compile(source, Sandbox::DEFAULT)
            .unwrap()
            .unknown()
    };
    assert_eq!(
        unknown(
            "{{ repository.owner }}/{{ repository.properties.team[0] | default(repository.name) | upper }}{% for t in repository.topics %}{{ t }}{% endfor %}{{ range(2) | length }}"
        ),
        Vec::<String>::new()
    );
    assert_eq!(unknown("{{ repository }}"), Vec::<String>::new());
    assert_eq!(
        unknown("{{ repository.title }} {{ event.project }} {{ nothing }}"),
        ["event.project", "nothing", "repository.title"]
    );
    assert_eq!(REPOSITORY_FIELDS.len(), 7);
}

#[test]
fn an_image_s_project_template_reads_the_image_s_name_beside_its_repository() {
    let named = ProjectName::compile(
        "{{ repository.name }}-{{ image | lower }}",
        Sandbox::DEFAULT,
    )
    .unwrap();
    assert_eq!(named.unknown_beside_image(), Vec::<String>::new());
    assert_eq!(named.unknown(), [IMAGE]);
    assert_eq!(
        named.render_image(&member(), "Adapter"),
        Ok("cli-adapter".to_owned())
    );
    assert_eq!(
        ProjectName::compile("{{ image.name }} {{ images }}", Sandbox::DEFAULT)
            .unwrap()
            .unknown_beside_image(),
        ["image.name", "images"]
    );
    assert_eq!(
        ProjectName::compile("{% if false %}x{% endif %}", Sandbox::DEFAULT)
            .unwrap()
            .render_image(&member(), "adapter")
            .map_err(|error| error.reason),
        Err("it names no project for adapter".to_owned())
    );
}

#[test]
fn a_project_name_whose_template_is_gone_names_none_and_reads_nothing() {
    let gone = ProjectName(Line {
        environment: Environment::new(),
        output: 8,
        name: PROJECT,
    });
    assert_eq!(
        gone.render(&member()).map_err(|error| error.name),
        Err("project".to_owned())
    );
    assert_eq!(gone.unknown(), Vec::<String>::new());
}

#[test]
fn an_actor_template_names_each_project_s_actor_on_one_line() {
    let named = |source: &str| {
        ActorName::compile(source, Sandbox::DEFAULT)
            .unwrap()
            .render("Plugin.Sonarr")
    };
    assert_eq!(
        named("{{ event.project | lower | replace('.', '-') }}"),
        Ok("plugin-sonarr".to_owned())
    );
    assert_eq!(
        named("lf_{{ event.project }}\n"),
        Ok("lf_Plugin.Sonarr".to_owned())
    );
    assert_eq!(
        named("{{ event.nothing }}").map_err(|error| error.name),
        Err("actor".to_owned())
    );
    assert_eq!(
        named("{% if false %}x{% endif %}"),
        Err(TemplateError {
            name: "actor".to_owned(),
            line: None,
            reason: "it names no actor for Plugin.Sonarr".to_owned()
        })
    );
    assert_eq!(
        ActorName::compile("{{ unclosed", Sandbox::DEFAULT)
            .map(|_| ())
            .map_err(|error| error.name),
        Err("actor".to_owned())
    );
}

#[test]
fn an_actor_template_reads_only_the_event_s_project_and_is_told_from_a_name() {
    let unknown = |source: &str| {
        ActorName::compile(source, Sandbox::DEFAULT)
            .unwrap()
            .unknown()
    };
    assert_eq!(
        unknown("{{ event.project | lower }}{{ range(2) | length }}"),
        Vec::<String>::new()
    );
    assert_eq!(
        unknown("{{ event.version }} {{ repository.name }}"),
        ["event.version", "repository.name"]
    );
    assert_eq!(ACTOR_FIELDS, ["project"]);
    for template in [
        "{{ event.project }}",
        "a{% if true %}b{% endif %}",
        "{# x #}a",
    ] {
        assert!(ActorName::templated(template), "{template}");
    }
    for name in ["lemonfiber", "php-mutation-gate", "{x}", "a}}"] {
        assert!(!ActorName::templated(name), "{name}");
    }
    let one = ActorName::compile("{{ event.project }}", Sandbox::DEFAULT).unwrap();
    assert_eq!(one.source(), "{{ event.project }}");
    assert_eq!(
        one,
        ActorName::compile("{{ event.project }}", Sandbox::DEFAULT).unwrap()
    );
    assert_ne!(
        one,
        ActorName::compile("{{ event.project | lower }}", Sandbox::DEFAULT).unwrap()
    );
}

fn of(project: &str) -> Event {
    Event::normalise(Draft {
        project: project.to_owned(),
        body: format!("**{project}** notes"),
        ..draft()
    })
    .unwrap()
}

#[test]
fn a_group_s_template_reads_its_members_lead_first_and_its_key() {
    let (core, plugin) = (of("core"), of("plugin"));
    let members = [&core, &plugin];
    let route = RouteId::new("train");
    let source = "{{ group.key }}: {% for member in events %}{{ member.project }} {{ member.body }}; {% endfor %}{{ event.project }}";
    let rendered = Templates::compile(&[("t", source, Form::Markdown)], Sandbox::DEFAULT)
        .unwrap()
        .render(
            "t",
            &Context {
                event: &core,
                route: &route,
                herald: "0.1.0",
                group: Some(crate::Group {
                    key: "v1 <b>",
                    events: &members,
                }),
                view: None,
            },
        )
        .unwrap();
    assert_eq!(
        rendered,
        "v1 \\<b\\>: core **core** notes; plugin **plugin** notes; core"
    );
}

#[test]
fn an_event_alone_is_its_template_s_only_member_in_no_group() {
    let alone = of("cli");
    assert_eq!(
        markdown(
            "{% for member in events %}{{ member.project }} {{ member.body }}{% endfor %} {% if group %}grouped{% else %}alone{% endif %}",
            &alone
        ),
        "cli **cli** notes alone"
    );
}

#[test]
fn a_report_template_reads_its_view_and_any_other_reads_none() {
    let event = event();
    let route = RouteId::new("queue");
    let board = crate::queue::board(
        &crate::queue::View::default(),
        &[crate::queue::tests::pull()],
        event.occurred(),
    );
    let source = "{% if view %}{{ view.name }} {{ view.total }}{% for group in view.groups %} {{ group.name }}{% endfor %}{% else %}none{% endif %}";
    let templates = Templates::compile(&[("t", source, Form::Line)], Sandbox::DEFAULT).unwrap();
    let rendered = |view| {
        templates
            .render(
                "t",
                &Context {
                    event: &event,
                    route: &route,
                    herald: "0.1.0",
                    group: None,
                    view,
                },
            )
            .unwrap()
    };
    assert_eq!(
        rendered(Some(crate::queue::Showing {
            view: "mine",
            board: &board,
        })),
        "mine 1 waiting-on-merge"
    );
    assert_eq!(rendered(None), "none");
}
