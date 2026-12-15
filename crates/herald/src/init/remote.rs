//! The repository's `origin` remote, read from its git config as a file:
//! no `git` process and no shell (ADR-0091 decision 3).

use std::path::{Path, PathBuf};

use lunarlight_gitconfig::{GitConfig, Limits, Remote, git_dir};

/// The remote whose URL herald reads.
const ORIGIN: &str = "origin";

/// The `origin` remote the git config `text` names, as git reads the
/// config, where it names one whose URL names a repository.
fn origin(text: &str) -> Option<Remote> {
    GitConfig::read(text, Limits::new()).ok()?.remote(ORIGIN)
}

/// The `origin` remote of the repository that holds `directory`, where
/// its git config names one herald reads.
pub(crate) fn of(directory: &Path) -> Option<Remote> {
    let text = std::fs::read_to_string(config_of(directory)?).ok()?;
    origin(&text)
}

/// The git config of the repository that holds `directory`: the nearest
/// `.git` at or above it, a directory or a worktree's file naming one.
fn config_of(directory: &Path) -> Option<PathBuf> {
    let directory = std::fs::canonicalize(directory).ok()?;
    directory.ancestors().find_map(|at| {
        let git = at.join(".git");
        if git.is_dir() {
            return Some(git.join("config"));
        }
        let named = std::fs::read_to_string(&git).ok()?;
        let gitdir = at.join(git_dir(&named)?);
        let common = std::fs::read_to_string(gitdir.join("commondir"))
            .map_or_else(|_| gitdir.clone(), |common| gitdir.join(common.trim()));
        Some(common.join("config"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn remote_of(url: &str) -> Option<(String, String)> {
        origin(&format!(
            "[core]\n\tbare = false\n[remote \"origin\"]\n\turl = {url}\n"
        ))
        .map(|remote| (remote.host().to_owned(), remote.path().to_owned()))
    }

    #[test]
    fn every_url_shape_git_takes_names_its_host_and_path() {
        for url in [
            "https://github.com/owner/app.git",
            "https://user@GitHub.com:443/owner/app/",
            "ssh://git@github.com:22/owner/app.git",
            "git@github.com:owner/app.git",
            "github.com:owner/app",
            "\"https://github.com/owner/app\"",
        ] {
            assert_eq!(
                remote_of(url),
                Some(("github.com".to_owned(), "owner/app".to_owned())),
                "{url}"
            );
        }
        assert_eq!(
            remote_of("https://gitlab.example/group/sub/app.git"),
            Some(("gitlab.example".to_owned(), "group/sub/app".to_owned()))
        );
    }

    #[test]
    fn a_url_naming_no_repository_is_not_read() {
        for url in [
            "https://github.com/owner",
            "https://github.com//app",
            "/srv/git/app.git",
            "../app",
            "https://@/owner/app",
        ] {
            assert_eq!(remote_of(url), None, "{url}");
        }
    }

    #[test]
    fn only_origin_s_url_is_read() {
        let text = "# kept by hand\n\n[remote \"upstream\"]\n\turl = https://github.com/up/app\n[branch \"main\"]\n\turl = x\n[remote \"origin\"]\n\tfetch = +refs/heads/*\n\turl = git@codeberg.org:me/app.git\n";
        assert_eq!(
            origin(text).map(|remote| remote.to_string()),
            Some("codeberg.org/me/app".to_owned())
        );
        assert_eq!(
            origin("[remote \"upstream\"]\nurl = https://github.com/up/app\n"),
            None
        );
        assert_eq!(origin("[remote]\nurl = https://github.com/up/app\n"), None);
    }
}
