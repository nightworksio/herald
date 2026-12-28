use herald_kinds::{Call, Host, Job, Permit, UNDOCUMENTED, When};
use lunarlight_http::Method;

/// What a Packagist source may do (ADR-0100).
pub(crate) const PERMITS: &[Permit] = &[
    Permit {
        feature: "read a package's versions",
        platform_permission: &[],
        why: "packagist.org serves a package's metadata with no credential",
        documented: &["https://packagist.org/apidoc#get-package-data"],
        when: When::Set("package"),
        job: Job::Apart,
        calls: &[METADATA],
    },
    Permit {
        feature: "read a private package's versions",
        platform_permission: &["Authentication Token"],
        why: "Private Packagist serves a package's metadata to an authentication token given access to it",
        documented: &[
            "https://packagist.com/docs/api/package-metadata",
            "https://packagist.com/docs/composer-authentication#organization-authentication-tokens",
        ],
        when: When::All(&[When::Set("package"), When::Set("token")]),
        job: Job::Apart,
        calls: &[METADATA, ORGANIZATION_METADATA],
    },
    Permit {
        feature: "list a vendor's packages",
        platform_permission: &[],
        why: "packagist.org lists a vendor's packages with no credential",
        documented: &["https://packagist.org/apidoc"],
        when: When::Set("vendor"),
        job: Job::Apart,
        calls: &[Call {
            method: Method::Get,
            path: "/packages/list.json",
        }],
    },
    Permit {
        feature: "list a vendor's packages from a Composer repository",
        platform_permission: &[UNDOCUMENTED],
        why: "Private Packagist's pages name no permission for its `packages.json`",
        documented: &[
            "https://packagist.com/docs/composer-authentication",
            "https://packagist.com/docs/api/package-metadata",
            "https://packagist.com/docs/composer-repository",
        ],
        when: When::Is("listing", "composer"),
        job: Job::Apart,
        calls: &[
            Call {
                method: Method::Get,
                path: "/packages.json",
            },
            Call {
                method: Method::Get,
                path: "/*/packages.json",
            },
        ],
    },
];

/// A package's metadata.
const METADATA: Call = Call {
    method: Method::Get,
    path: "/p2/{}/{}",
};

/// A package's metadata in an organization's repository.
const ORGANIZATION_METADATA: Call = Call {
    method: Method::Get,
    path: "/*/p2/{}/{}",
};

/// The hosts a Packagist source calls.
pub(crate) const HOSTS: &[Host] = &[
    Host {
        origin: "{api=https://repo.packagist.org}",
        when: When::Always,
    },
    Host {
        origin: "{listing_api=https://packagist.org}",
        when: When::Set("vendor"),
    },
];

/// What a Packagist source's requests carry.
pub(crate) const CARRIES: &[&str] = &[
    "`token`, where set, as Basic `token:<token>`",
    "`Accept: application/json` and herald's `User-Agent`",
    "`If-None-Match` and `If-Modified-Since` from the last answer",
];
