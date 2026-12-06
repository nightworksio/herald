//! How herald keeps a secret too long for one value of Spin's key-value
//! store in pieces there (ADR-0017): under the secret's Spin name and a
//! number, `herald_app_key.1`, `herald_app_key.2` and on, at most [`MOST`]
//! pieces of at most [`PIECE`] bytes each, joined in order up to the first
//! missing key. herald's Spin build joins them, and the pieces writer
//! writes and removes them.

/// The key-value store the pieces are kept in: Spin's `default`, the one
/// store Akamai Functions offers.
pub const STORE: &str = "default";

/// The most pieces a secret is kept in.
pub const MOST: usize = 16;

/// The most bytes a piece holds: the most a value of Akamai Functions'
/// key-value store holds.
pub const PIECE: usize = 1024;

/// One change to the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step<'a> {
    /// The key is set to the bytes.
    Set(String, &'a [u8]),
    /// The key is deleted, where it is kept.
    Delete(String),
}

/// The name Spin gives herald's `name`: in lower case, as Spin names its
/// variables, so `HERALD_APP_KEY` is `herald_app_key`.
#[must_use]
pub fn spin_name(name: &str) -> String {
    name.to_ascii_lowercase()
}

/// The key piece `index` of herald's secret `name` is kept under, counting
/// from 1.
#[must_use]
pub fn key(name: &str, index: usize) -> String {
    format!("{}.{index}", spin_name(name))
}

/// The secret `name` joined from its pieces, each key as `get` reads it:
/// the pieces in order up to the first missing one, or `None` where there
/// is no first.
///
/// # Errors
///
/// Where `get` fails, the secret is kept in more than [`MOST`] pieces, or
/// its pieces do not join into UTF-8 text.
pub fn joined(
    name: &str,
    mut get: impl FnMut(&str) -> Result<Option<Vec<u8>>, String>,
) -> Result<Option<String>, String> {
    let mut value = Vec::new();
    let mut read = 0;
    for index in 1..=MOST {
        let Some(piece) = get(&key(name, index))? else {
            break;
        };
        value.extend(piece);
        read = index;
    }
    if read == 0 {
        return Ok(None);
    }
    if read == MOST && get(&key(name, MOST + 1))?.is_some() {
        return Err(format!("{name} is kept in more than {MOST} pieces"));
    }
    String::from_utf8(value)
        .map(Some)
        .map_err(|_| format!("the pieces of {name} do not join into UTF-8 text"))
}

/// The steps that keep `value` as the pieces of the secret `name`: each
/// piece set in order, then every key after the last up to the one past
/// [`MOST`] deleted, so nothing of a longer value it replaces is joined.
///
/// # Errors
///
/// Where `value` is empty or needs more than [`MOST`] pieces.
pub fn written<'a>(name: &str, value: &'a str) -> Result<Vec<Step<'a>>, String> {
    if value.is_empty() {
        return Err(format!("{name} is given no value"));
    }
    let pieces: Vec<&[u8]> = value.as_bytes().chunks(PIECE).collect();
    if pieces.len() > MOST {
        return Err(format!(
            "{name} would need {} pieces; a secret is kept in at most {MOST} of {PIECE} bytes",
            pieces.len()
        ));
    }
    let mut steps: Vec<Step<'a>> = pieces
        .iter()
        .zip(1..)
        .map(|(piece, index)| Step::Set(key(name, index), piece))
        .collect();
    steps.extend(deleted(name, pieces.len() + 1));
    Ok(steps)
}

/// The steps that remove every piece of the secret `name`, up to the one
/// past [`MOST`].
#[must_use]
pub fn removed(name: &str) -> Vec<Step<'static>> {
    deleted(name, 1)
}

/// Every key of `name` from `first` to the one past [`MOST`], deleted.
fn deleted<'a>(name: &str, first: usize) -> Vec<Step<'a>> {
    (first..=MOST + 1)
        .map(|index| Step::Delete(key(name, index)))
        .collect()
}

#[cfg(test)]
mod tests;
