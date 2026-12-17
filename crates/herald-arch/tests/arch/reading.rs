//! A workspace is read as the rules need it: each package built alone,
//! through its normal and build dependencies.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

use herald_arch::{Dependency, Kind, Workspace, read};

fn write(root: &Path, path: &str, contents: &str) -> io::Result<()> {
    let path = root.join(path);
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }
    fs::write(path, contents)
}

/// The workspace at `root`, its lockfile written first, as the rules read
/// it against the lockfile a repository commits.
fn locked(root: &Path) -> io::Result<Workspace> {
    let written = Command::new(env::var_os("CARGO").unwrap_or(OsString::from("cargo")))
        .args(["generate-lockfile", "--offline", "--manifest-path"])
        .arg(root.join("Cargo.toml"))
        .status()?;
    if !written.success() {
        return Err(io::Error::other("cargo could not write the lockfile"));
    }
    read(root).map_err(io::Error::other)
}

fn member(root: &Path, name: &str, dependencies: &str) -> io::Result<()> {
    write(
        root,
        &format!("{name}/Cargo.toml"),
        &format!(
            "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n{dependencies}"
        ),
    )?;
    write(root, &format!("{name}/src/lib.rs"), "")
}

#[test]
fn a_workspace_is_read_with_its_kinds_reach_and_clippy_configs() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let root = root.path();
    write(
        root,
        "Cargo.toml",
        "[workspace]\nresolver = \"3\"\nmembers = [\"app\", \"lib\", \"deep\", \"testkit\", \"builder\"]\n",
    )?;
    member(
        root,
        "app",
        "[dependencies]\nlib = { path = \"../lib\" }\ndeep = { path = \"../deep\", optional = true }\n\n[dev-dependencies]\ntestkit = { path = \"../testkit\" }\n\n[build-dependencies]\nbuilder = { path = \"../builder\" }\n",
    )?;
    member(
        root,
        "lib",
        "[dependencies]\ndeep = { path = \"../deep\" }\n",
    )?;
    member(root, "deep", "")?;
    member(root, "testkit", "")?;
    member(root, "builder", "")?;
    write(root, "deep/clippy.toml", "")?;

    let workspace = locked(root)?;

    let app = workspace
        .packages
        .iter()
        .find(|package| package.name == "app")
        .unwrap();
    let declared: Vec<(&str, Kind, bool)> = app
        .dependencies
        .iter()
        .map(
            |Dependency {
                 name,
                 kind,
                 optional,
             }| (name.as_str(), *kind, *optional),
        )
        .collect();
    assert_eq!(
        declared,
        [
            ("deep", Kind::Normal, true),
            ("lib", Kind::Normal, false),
            ("testkit", Kind::Dev, false),
            ("builder", Kind::Build, false)
        ]
    );
    assert_eq!(
        app.reaches.keys().map(String::as_str).collect::<Vec<_>>(),
        ["builder", "deep", "lib"]
    );
    let configured: Vec<&str> = workspace
        .packages
        .iter()
        .filter(|package| package.own_clippy_config)
        .map(|package| package.name.as_str())
        .collect();
    assert_eq!(configured, ["deep"]);
    Ok(())
}

#[test]
fn a_package_reaches_only_what_a_build_of_it_alone_turns_on() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let root = root.path();
    write(
        root,
        "Cargo.toml",
        "[workspace]\nresolver = \"3\"\nmembers = [\"core\", \"wide\", \"runtime\"]\n",
    )?;
    member(
        root,
        "core",
        "[dependencies]\nruntime = { path = \"../runtime\", optional = true }\n\n[features]\nsystem = [\"dep:runtime\"]\n",
    )?;
    member(
        root,
        "wide",
        "[dependencies]\ncore = { path = \"../core\", features = [\"system\"] }\n",
    )?;
    member(root, "runtime", "")?;

    let workspace = locked(root)?;

    let reaches = |name: &str| {
        workspace
            .packages
            .iter()
            .find(|package| package.name == name)
            .map(|package| package.reaches.keys().cloned().collect::<Vec<_>>())
    };
    assert_eq!(reaches("core"), Some(vec![]));
    assert_eq!(
        reaches("wide"),
        Some(vec!["core".to_owned(), "runtime".to_owned()])
    );
    Ok(())
}
