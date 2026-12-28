//! PyPI, and any Python package index serving the JSON form of the Simple
//! repository API (PEP 691) at version 1.1 or a later 1.x, which names a
//! project's versions and each file's upload time (PEP 700) (ADR-0123).

use herald_kinds::{Call, Host, Job, Permit, UNDOCUMENTED, When};
use lunarlight_http::Method;

/// What a PyPI source may do (ADR-0100).
pub(crate) const PERMITS: &[Permit] = &[
    Permit {
        feature: "read a project's versions",
        platform_permission: &[],
        why: "PyPI serves every project's page of the Simple API with no credential",
        documented: &["https://docs.pypi.org/api/index-api/"],
        when: When::Set("package"),
        job: Job::Apart,
        calls: &[PROJECT],
    },
    Permit {
        feature: "read a project's versions on a private index",
        platform_permission: &[UNDOCUMENTED],
        why: "a private index serving the Simple API takes the username and token it issues as HTTP Basic, under a permission each index names its own way",
        documented: &[
            "https://packaging.python.org/en/latest/specifications/simple-repository-api/",
        ],
        when: When::All(&[When::Set("package"), When::Set("token")]),
        job: Job::Apart,
        calls: &[PROJECT],
    },
];

/// A project's page of the Simple API.
const PROJECT: Call = Call {
    method: Method::Get,
    path: "/simple/{}/",
};

/// The hosts a PyPI source calls.
pub(crate) const HOSTS: &[Host] = &[Host {
    origin: "{api=https://pypi.org/simple}",
    when: When::Always,
}];

/// What a PyPI source's requests carry.
pub(crate) const CARRIES: &[&str] = &[
    "`username` and `token`, where set, as HTTP Basic",
    "`Accept: application/vnd.pypi.simple.v1+json`, with the Simple API's HTML forms after it, and herald's `User-Agent`",
    "`If-None-Match` and `If-Modified-Since` from the last answer",
];
