//! Prints `src/messages.rs`, what herald says in a chat, from the catalog in
//! `messages/`.

use std::error::Error;

use lunarlight_catalog::{Catalog, Limits};

#[expect(clippy::print_stdout, reason = "the module is this tool's output")]
fn main() -> Result<(), Box<dyn Error>> {
    let files = [
        ("catalog.toml", include_str!("../messages/catalog.toml")),
        ("en.toml", include_str!("../messages/en.toml")),
    ];
    let written = Catalog::read(files, Limits::new())?
        .code()
        .map_err(|found| {
            let faults: Vec<String> = found.iter().map(ToString::to_string).collect();
            faults.join("\n")
        })?;
    for code in written {
        print!("{}", code.text());
    }
    Ok(())
}
