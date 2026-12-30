//! Which forge serves a web host, and where its REST API is.

use herald_core::Address;
use lunarlight_forge::{
    CODEBERG_HOST, GITHUB_HOST, GITLAB_HOST, api_of, container_registry_of, forge_of,
};

use crate::forge::Forge;

impl From<Forge> for lunarlight_forge::Forge {
    fn from(forge: Forge) -> Self {
        match forge {
            Forge::GitHub => Self::GitHub,
            Forge::GitLab => Self::GitLab,
            Forge::Forgejo => Self::Forgejo,
        }
    }
}

impl From<lunarlight_forge::Forge> for Forge {
    fn from(forge: lunarlight_forge::Forge) -> Self {
        match forge {
            lunarlight_forge::Forge::GitHub => Self::GitHub,
            lunarlight_forge::Forge::GitLab => Self::GitLab,
            lunarlight_forge::Forge::Forgejo => Self::Forgejo,
        }
    }
}

impl Forge {
    /// The web host of the forge's public instance: github.com, gitlab.com
    /// and Codeberg.
    #[must_use]
    pub const fn public_host(self) -> &'static str {
        match self {
            Self::GitHub => GITHUB_HOST,
            Self::GitLab => GITLAB_HOST,
            Self::Forgejo => CODEBERG_HOST,
        }
    }

    /// The REST API of the forge's public instance.
    #[must_use]
    pub const fn public_api(self) -> &'static str {
        self.api().url
    }

    /// The forge whose web pages `host` serves, where herald knows it
    /// unasked: a public instance's, or a GHE.com tenant's.
    #[must_use]
    pub fn at(host: &str) -> Option<Self> {
        forge_of(host).map(Self::from)
    }

    /// The REST API of the forge's instance whose web pages `host` serves:
    /// the public instance's own; a GHE.com tenant's `https://api.<host>`;
    /// a GitHub Enterprise Server's `https://<host>/api/v3`, a GitLab's
    /// `/api/v4` and a Forgejo's `/api/v1`; none where `host` is no host.
    #[must_use]
    pub fn api_at(self, host: &str) -> Option<String> {
        let address = Address::parse(&format!("https://{host}"))?;
        api_of(self.into(), &address.authority()).ok()
    }

    /// Whether the REST API at `api` is a GitHub Enterprise Server's: on
    /// GitHub, and neither github.com's nor a GHE.com tenant's.
    #[must_use]
    pub fn server_api(self, api: &str) -> bool {
        self == Self::GitHub && herald_wire::github::server(api)
    }

    /// The host of the container registry beside the REST API at `api`, with
    /// any port: ghcr.io beside api.github.com, `containers.acme.ghe.com`
    /// beside a GHE.com tenant's `https://api.acme.ghe.com`, and
    /// `containers.ghe.example` beside a GitHub Enterprise Server's
    /// `https://ghe.example/api/v3`; none where `api` names none.
    pub(crate) fn registry_at(self, api: &str) -> Option<String> {
        container_registry_of(self.into(), Address::parse(api)?.written())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_s_api_is_github_s_on_neither_github_com_nor_ghe_com() {
        assert!(Forge::GitHub.server_api("https://ghes.example/api/v3"));
        for api in ["https://api.github.com", "https://api.acme.ghe.com/"] {
            assert!(!Forge::GitHub.server_api(api));
        }
        assert!(!Forge::Forgejo.server_api("https://forge.example/api/v1"));
    }

    #[test]
    fn containers_are_named_on_the_registry_beside_each_kind_of_github_s_rest_api() {
        for (api, registry) in [
            ("https://api.github.com/", Some("ghcr.io")),
            ("https://api.acme.ghe.com", Some("containers.acme.ghe.com")),
            ("https://ghe.example/api/v3", Some("containers.ghe.example")),
            (
                "https://g\u{ef}thub.example:8443/api/v3",
                Some("containers.xn--gthub-cta.example:8443"),
            ),
            ("not a url", None),
        ] {
            assert_eq!(Forge::GitHub.registry_at(api).as_deref(), registry, "{api}");
        }
    }

    #[test]
    fn a_public_instance_s_host_names_its_forge_and_its_own_api() {
        for (forge, api) in [
            (Forge::GitHub, "https://api.github.com"),
            (Forge::GitLab, "https://gitlab.com/api/v4"),
            (Forge::Forgejo, "https://codeberg.org/api/v1"),
        ] {
            assert_eq!(Forge::at(forge.public_host()), Some(forge));
            assert_eq!(forge.api_at(forge.public_host()), Some(api.to_owned()));
            assert_eq!(forge.public_api(), api);
        }
    }

    #[test]
    fn a_ghe_com_tenant_is_github_with_its_api_host() {
        assert_eq!(Forge::at("acme.ghe.com"), Some(Forge::GitHub));
        assert_eq!(
            Forge::GitHub.api_at("acme.ghe.com"),
            Some("https://api.acme.ghe.com".to_owned())
        );
    }

    #[test]
    fn another_host_is_asked_and_takes_its_forge_s_api_path() {
        assert_eq!(Forge::at("forge.example"), None);
        assert_eq!(Forge::at("ghe.com"), None);
        assert_eq!(
            Forge::GitHub.api_at("ghe.example"),
            Some("https://ghe.example/api/v3".to_owned())
        );
        assert_eq!(
            Forge::GitLab.api_at("gitlab.example"),
            Some("https://gitlab.example/api/v4".to_owned())
        );
        assert_eq!(
            Forge::Forgejo.api_at("forge.example"),
            Some("https://forge.example/api/v1".to_owned())
        );
    }
    #[test]
    fn a_host_is_read_as_a_client_reaches_it_and_no_host_has_no_api() {
        assert_eq!(
            Forge::GitHub.api_at("g\u{ef}thub.example"),
            Some("https://xn--gthub-cta.example/api/v3".to_owned())
        );
        assert_eq!(
            Forge::GitLab.api_at("gitlab.example:8443"),
            Some("https://gitlab.example:8443/api/v4".to_owned())
        );
        assert_eq!(Forge::GitLab.api_at("not a host"), None);
    }

    #[test]
    fn each_forge_is_lunarlight_s_of_the_same_name() {
        for forge in Forge::ALL {
            let theirs = lunarlight_forge::Forge::from(forge);
            assert_eq!(theirs.name(), forge.kind());
            assert_eq!(Forge::from(theirs), forge);
        }
    }
}
