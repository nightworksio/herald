//! The templates herald ships, one for each kind it announces, named
//! `herald:<kind>`: a route of any config names one as its `template`,
//! and a `[templates."herald:<kind>"]` table replaces it (ADR-0095).

use std::fmt::Write as _;

use herald_core::{Kind, TemplateName};

use crate::presets::SHIPPED_PREFIX;
use crate::views::{
    DEQUEUED_BODY, DEQUEUED_TITLE, NUDGE_BODY, NUDGE_TITLE, QUEUE_BODY, QUEUE_TEMPLATE,
    QUEUE_TITLE, READINESS_BODY, READINESS_TITLE, RERUN_BODY, RERUN_TITLE,
};

/// The title of `herald:release` and of `herald:announce-releases`'s
/// template.
macro_rules! release_title {
    () => {
        concat!("{{ event.project }}", $crate::shipped::versioned!())
    };
}

/// The version a title ends in, and ` · pre-release` where it is one.
macro_rules! versioned {
    () => {
        " {{ event.attributes.version }}{% if event.attributes.prerelease %} · pre-release{% endif %}"
    };
}

/// The title that names the project, then the event's own title: of most
/// shipped templates, and of `herald:security-alerts-private`'s.
macro_rules! titled {
    () => {
        "{{ event.project }}: {{ event.title }}"
    };
}

/// The body that shows the event's own body: of most shipped templates,
/// and of `herald:announce-releases`'s.
macro_rules! event_body {
    () => {
        "{{ event.body }}"
    };
}

/// The body of `herald:alert` and of `herald:security-alerts-private`'s
/// template.
macro_rules! alert_body {
    () => {
        "{% if event.attributes.severity %}Severity: {{ event.attributes.severity }}.{% endif %}"
    };
}

pub(crate) use {alert_body, event_body, release_title, titled, versioned};

/// The title of `herald:package-version`.
const PACKAGE_TITLE: &str = concat!(
    "{{ event.project }}{% if event.attributes.package %} {{ event.attributes.package }}{% endif %}",
    versioned!()
);

/// Who opened a pull request or an issue, as a list's item, where the
/// forge names them.
macro_rules! authored {
    () => {
        "{% if event.attributes.author %}- by {{ event.attributes.author }}\n{% endif %}"
    };
}

/// A pull request's or an issue's labels, as a list's item, where it
/// carries any.
macro_rules! labelled {
    () => {
        "{% if event.attributes.labels %}- labels: {{ event.attributes.labels }}\n{% endif %}"
    };
}

/// The body of `herald:pull-request`: who opened it, the branches it
/// merges from and into, and its labels, each where the forge names it.
const PULL_BODY: &str = concat!(
    authored!(),
    "{% if event.attributes.head and event.attributes.base %}- {{ event.attributes.head }} into {{ event.attributes.base }}\n{% endif %}",
    labelled!()
);

/// The body of `herald:issue`: who opened it and its labels, each where
/// the forge names it.
const ISSUE_BODY: &str = concat!(authored!(), labelled!());

/// The body of `herald:deployment`: its description, then the commit it
/// deployed and who made it, each where the forge names it.
const DEPLOYMENT_BODY: &str = concat!(
    "{{ event.body }}",
    "{% if event.body and (event.attributes.commit or event.attributes.creator) %}\n\n{% endif %}",
    "{% if event.attributes.commit %}- commit {{ event.attributes.commit }}\n{% endif %}",
    "{% if event.attributes.creator %}- by {{ event.attributes.creator }}\n{% endif %}"
);

/// A template herald ships for a kind.
#[derive(Debug, Clone, Copy)]
pub struct KindTemplate {
    /// The kind it renders.
    pub kind: &'static Kind,
    /// Its title.
    pub title: &'static str,
    /// Its body.
    pub body: &'static str,
}

impl KindTemplate {
    /// Its name, `herald:<kind>`.
    #[must_use]
    pub fn name(&self) -> TemplateName {
        TemplateName::new(format!("{SHIPPED_PREFIX}{}", self.kind))
    }
}

/// The template herald ships for each kind it announces, in the order
/// herald ships the kinds.
pub const KIND_TEMPLATES: &[KindTemplate] = &[
    KindTemplate {
        kind: &Kind::RELEASE,
        title: release_title!(),
        body: event_body!(),
    },
    KindTemplate {
        kind: &Kind::PACKAGE_VERSION,
        title: PACKAGE_TITLE,
        body: event_body!(),
    },
    KindTemplate {
        kind: &Kind::FEED_ENTRY,
        title: titled!(),
        body: event_body!(),
    },
    KindTemplate {
        kind: &Kind::MESSAGE,
        title: titled!(),
        body: event_body!(),
    },
    KindTemplate {
        kind: &Kind::RUN,
        title: titled!(),
        body: event_body!(),
    },
    KindTemplate {
        kind: &Kind::ALERT,
        title: titled!(),
        body: alert_body!(),
    },
    KindTemplate {
        kind: &Kind::PULL_REQUEST,
        title: titled!(),
        body: PULL_BODY,
    },
    KindTemplate {
        kind: &Kind::ISSUE,
        title: titled!(),
        body: ISSUE_BODY,
    },
    KindTemplate {
        kind: &Kind::MILESTONE,
        title: titled!(),
        body: event_body!(),
    },
    KindTemplate {
        kind: &Kind::DEPLOYMENT,
        title: titled!(),
        body: DEPLOYMENT_BODY,
    },
    KindTemplate {
        kind: &Kind::REPORT,
        title: QUEUE_TITLE,
        body: QUEUE_BODY,
    },
    KindTemplate {
        kind: &Kind::NUDGE,
        title: NUDGE_TITLE,
        body: NUDGE_BODY,
    },
    KindTemplate {
        kind: &Kind::RERUN,
        title: RERUN_TITLE,
        body: RERUN_BODY,
    },
    KindTemplate {
        kind: &Kind::DEQUEUED,
        title: DEQUEUED_TITLE,
        body: DEQUEUED_BODY,
    },
    KindTemplate {
        kind: &Kind::READINESS,
        title: READINESS_TITLE,
        body: READINESS_BODY,
    },
];

/// The template herald ships for `kind`, where it ships one.
#[must_use]
pub fn kind_template(kind: &Kind) -> Option<&'static KindTemplate> {
    KIND_TEMPLATES.iter().find(|template| template.kind == kind)
}

/// The settings reference's section on the templates herald ships.
pub(crate) fn reference() -> String {
    let mut out = format!(
        "\n## Shipped templates\n\nThe template herald ships for each kind it announces, named `{SHIPPED_PREFIX}<kind>`, which a route of any config names as its `template` and a `[templates.\"{SHIPPED_PREFIX}<kind>\"]` table replaces. A board renders `{QUEUE_TEMPLATE}`, the same template as `{SHIPPED_PREFIX}{}`, where it names none.\n\n```toml\n",
        Kind::REPORT
    );
    for (index, template) in KIND_TEMPLATES.iter().enumerate() {
        let gap = if index == 0 { "" } else { "\n" };
        let _ = write!(
            out,
            "{gap}[templates.\"{}\"]\ntitle = {}\nbody = {}\n",
            template.name().as_str(),
            serde_json::Value::from(template.title),
            serde_json::Value::from(template.body),
        );
    }
    out.push_str("```\n");
    out
}

#[cfg(test)]
mod tests {
    use herald_core::Kind;

    use super::{KIND_TEMPLATES, kind_template, reference};
    use crate::views::{
        DEQUEUED_TEMPLATE, NUDGE_TEMPLATE, QUEUE_BODY, QUEUE_TITLE, READINESS_TEMPLATE,
        RERUN_TEMPLATE,
    };

    #[test]
    fn the_reference_writes_each_template_as_a_table_that_reads_back_to_it() {
        let written = reference();
        let toml = written
            .split_once("```toml\n")
            .and_then(|(_, rest)| rest.strip_suffix("```\n"))
            .unwrap();
        let read: toml::Table = toml::from_str(toml).unwrap();
        let read = read["templates"].as_table().unwrap();
        assert_eq!(read.len(), KIND_TEMPLATES.len());
        for template in KIND_TEMPLATES {
            let table = &read[template.name().as_str()];
            assert_eq!(
                (table["title"].as_str(), table["body"].as_str()),
                (Some(template.title), Some(template.body))
            );
        }
        assert!(
            written.contains("A board renders `herald:queue`, the same template as `herald:report`, where it names none."),
            "{written}"
        );
    }

    #[test]
    fn a_kind_s_template_herald_named_before_is_its_shipped_template() {
        for (kind, name) in [
            (Kind::NUDGE, NUDGE_TEMPLATE),
            (Kind::RERUN, RERUN_TEMPLATE),
            (Kind::DEQUEUED, DEQUEUED_TEMPLATE),
            (Kind::READINESS, READINESS_TEMPLATE),
        ] {
            assert_eq!(kind_template(&kind).unwrap().name().as_str(), name);
        }
        let report = kind_template(&Kind::REPORT).unwrap();
        assert_eq!((report.title, report.body), (QUEUE_TITLE, QUEUE_BODY));
    }
}
