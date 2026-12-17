//! Writes the gallery `.docs/gallery` holds (ADR-0095 decision 5); with
//! `--site <directory>`, the site built from the committed pages into
//! that directory (ADR-0095 decision 6).

use std::path::Path;

use herald_compose::gallery::{GALLERY, Page, gallery, site};

#[path = "gallery/committed.rs"]
mod committed;

#[expect(
    clippy::disallowed_methods,
    reason = "this tool reads its arguments and replaces the gallery's directory"
)]
fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [] => {
            let root = Path::new(GALLERY);
            if root.exists() {
                std::fs::remove_dir_all(root).map_err(|error| error.to_string())?;
            }
            written(root, pollster::block_on(gallery())?)
        }
        [flag, directory] if flag == "--site" => written(
            Path::new(directory),
            site(&committed::read(Path::new(GALLERY), "")?)?,
        ),
        _ => Err("usage: gallery [--site <directory>]".to_owned()),
    }
}

/// `pages` written under `root`.
#[expect(
    clippy::disallowed_methods,
    reason = "this tool writes the gallery and its site"
)]
fn written(root: &Path, pages: Vec<Page>) -> Result<(), String> {
    for page in pages {
        let path = root.join(&page.path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        std::fs::write(&path, page.text).map_err(|error| error.to_string())?;
    }
    Ok(())
}
