//! `herald preset`: the tables a `[presets.<name>]` table expands to,
//! printed, or written into the config in its place (ADR-0092 decision 5).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use herald_core::Lines;
use lunarlight_config::toml::Value;
use tokio::io::AsyncBufRead;

use crate::asking::Asking;
use crate::cli::Presetting;
use crate::edited::read;
use crate::{Beside, DONE, STOPPED};

/// What `herald preset` was asked, answered against the config at `path`.
pub(crate) async fn presetting(
    path: &str,
    vars: &BTreeMap<String, String>,
    asked: &Presetting,
    answers: &mut (dyn AsyncBufRead + Send + Unpin),
    out: &mut dyn Write,
) -> Result<u8, Lines> {
    let text = crate::text(path)?;
    let name = match asked {
        Presetting::Show { name } | Presetting::Eject { name, .. } => name,
    };
    let expanded = expanded(path, &text, name, vars)?;
    let Presetting::Eject { yes, print, .. } = asked else {
        let _ = write!(out, "{expanded}");
        return Ok(DONE);
    };
    let ejected = ejected(&text, name, &expanded)?;
    crate::loaded(path, &ejected, vars)?;
    if *print {
        let _ = write!(out, "{ejected}");
        return Ok(DONE);
    }
    let mut asking = Asking {
        answers,
        out,
        yes: *yes,
    };
    let _ = write!(asking.out, "{expanded}");
    if !asking
        .confirmed(&format!(
            "Write these tables into {path} in place of [presets.{name}]?"
        ))
        .await
    {
        asking.say(crate::UNWRITTEN);
        return Ok(STOPPED);
    }
    crate::rewrite(path, ejected)?;
    asking.say(&format!(
        "Wrote the tables [presets.{name}] expanded to into {path} in its place."
    ));
    Ok(DONE)
}

/// The tables the config `text` at `path` expands `[presets.<name>]` to,
/// as `herald.toml` would write them.
fn expanded(
    path: &str,
    text: &str,
    name: &str,
    vars: &BTreeMap<String, String>,
) -> Result<String, Lines> {
    let directory = Path::new(path).parent().unwrap_or(Path::new(""));
    let tables = herald_config::expansion(path, text, &Beside::new(directory, vars)?, name)?;
    Ok(tables.to_string())
}

/// The config `text` with `[presets.<name>]` taken out and the tables it
/// expanded to, `expanded`, written in its place as the expansion writes
/// them.
fn ejected(text: &str, name: &str, expanded: &str) -> Result<String, String> {
    let mut file = read(text)?;
    let tables = read(expanded)?;
    if file.get(&["presets", name]).is_some() {
        crate::worded(file.remove(&["presets", name]))?;
    }
    if file.get(&["presets"]) == Some(Value::Table(Vec::new())) {
        crate::worded(file.remove(&["presets"]))?;
    }
    let mut sections: Vec<String> = Vec::new();
    for (path, _) in tables.settings() {
        if let Some(section) = path.into_iter().next()
            && !sections.contains(&section)
        {
            sections.push(section);
        }
    }
    for section in &sections {
        if file.sectioned(&[section]) == Some(false) {
            return Err(format!(
                "the config writes {section} inline, where eject adds tables; write it as [[{section}]] or [{section}.<name>] tables first"
            ));
        }
        match tables.get(&[section]) {
            Some(Value::List(items)) => {
                for item in 0..items.len() {
                    let at = item.to_string();
                    crate::worded(file.splice(&[section], &tables, &[section, &at]))?;
                }
            }
            Some(Value::Table(named)) => {
                for (key, _) in named {
                    let path = [section, &key];
                    crate::worded(file.splice(&path, &tables, &path))?;
                }
            }
            _ => {
                return Err(format!(
                    "the expanded {section} cannot be written in its place"
                ));
            }
        }
    }
    Ok(file.text().to_owned())
}

#[cfg(test)]
mod tests {
    use super::ejected;

    const EXPANDED: &str = "[templates.a]\nbody = \"b\"\n";

    #[test]
    fn a_presets_table_left_empty_goes_with_the_preset() {
        let written = ejected(
            "version = 1\n\n[presets]\n\n[presets.team]\nuse = \"x\"\n",
            "team",
            EXPANDED,
        )
        .unwrap();
        assert!(
            !written.contains("[presets") && written.ends_with(EXPANDED),
            "{written}"
        );
    }

    #[test]
    fn a_config_without_the_preset_takes_the_tables_alone() {
        let written = ejected("version = 1\n", "team", EXPANDED).unwrap();
        assert!(written.contains("[templates.a]"), "{written}");
    }

    #[test]
    fn a_table_the_config_writes_is_replaced_and_a_value_of_its_name_refused() {
        let replaced = ejected(
            "version = 1\n\n[templates.a]\nbody = \"x\"\n",
            "team",
            EXPANDED,
        );
        assert_eq!(replaced, Ok(format!("version = 1\n\n{EXPANDED}")));
        let refused = ejected("version = 1\n\n[templates]\na = \"x\"\n", "team", EXPANDED);
        assert_eq!(
            refused,
            Err("line 4, column 1: the path steps into a value of another kind".to_owned())
        );
    }

    #[test]
    fn an_expanded_value_that_is_no_table_is_refused() {
        assert_eq!(
            ejected("version = 1\n", "team", "store = 1\n"),
            Err("the expanded store cannot be written in its place".to_owned())
        );
    }
}
