//! The gallery's pages as they are committed.

use std::path::Path;

use super::Page;

/// Every file under `root`'s directory `within`, by its path under `root`,
/// in the order of their paths.
#[expect(
    clippy::disallowed_methods,
    reason = "the committed pages are read to compare them or to build the site from"
)]
pub fn read(root: &Path, within: &str) -> Result<Vec<Page>, String> {
    let mut pages = Vec::new();
    let entries = std::fs::read_dir(root.join(within)).map_err(|error| error.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if within.is_empty() {
            name
        } else {
            format!("{within}/{name}")
        };
        if entry.path().is_dir() {
            pages.extend(read(root, &path)?);
        } else {
            let text = std::fs::read_to_string(entry.path()).map_err(|error| error.to_string())?;
            pages.push(Page { path, text });
        }
    }
    pages.sort_by(|one, other| one.path.cmp(&other.path));
    Ok(pages)
}
