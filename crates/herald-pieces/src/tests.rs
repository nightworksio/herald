use super::*;

/// What a store keeping `count` pieces of `HERALD_APP_KEY` gives for a key:
/// the piece's number and a comma.
fn kept(count: usize) -> impl FnMut(&str) -> Result<Option<Vec<u8>>, String> {
    move |key: &str| {
        let index: usize = key
            .strip_prefix("herald_app_key.")
            .and_then(|index| index.parse().ok())
            .unwrap_or(0);
        Ok((1..=count)
            .contains(&index)
            .then(|| format!("{index},").into_bytes()))
    }
}

/// The store `steps` leave, starting from `store`.
fn applied(mut store: Vec<(String, Vec<u8>)>, steps: &[Step<'_>]) -> Vec<(String, Vec<u8>)> {
    for step in steps {
        match step {
            Step::Set(key, piece) => {
                store.retain(|(kept, _)| kept != key);
                store.push((key.clone(), piece.to_vec()));
            }
            Step::Delete(key) => store.retain(|(kept, _)| kept != key),
        }
    }
    store
}

fn read(store: &[(String, Vec<u8>)]) -> Result<Option<String>, String> {
    joined("HERALD_APP_KEY", |key| {
        Ok(store
            .iter()
            .find(|(kept, _)| kept == key)
            .map(|(_, piece)| piece.clone()))
    })
}

#[test]
fn a_secret_s_pieces_are_named_after_its_spin_name() {
    assert_eq!(spin_name("HERALD_APP_KEY"), "herald_app_key");
    assert_eq!(key("HERALD_APP_KEY", 1), "herald_app_key.1");
    assert_eq!(key("HERALD_APP_KEY", 17), "herald_app_key.17");
    assert_eq!((STORE, MOST, PIECE), ("default", 16, 1024));
}

#[test]
fn pieces_are_joined_in_order_up_to_the_first_missing_one() {
    assert_eq!(joined("HERALD_APP_KEY", kept(0)), Ok(None));
    assert_eq!(
        joined("HERALD_APP_KEY", kept(3)),
        Ok(Some("1,2,3,".to_owned()))
    );
    assert_eq!(
        joined("HERALD_APP_KEY", kept(16)).map(|text| text.map(|text| text.matches(',').count())),
        Ok(Some(16))
    );
    let mut asked = Vec::new();
    let _ = joined("HERALD_APP_KEY", |key| {
        asked.push(key.to_owned());
        Ok((key != "herald_app_key.3").then(|| b"-".to_vec()))
    });
    assert_eq!(
        asked,
        ["herald_app_key.1", "herald_app_key.2", "herald_app_key.3"]
    );
}

#[test]
fn a_secret_in_more_pieces_than_are_read_or_not_utf8_or_unreadable_is_refused() {
    assert_eq!(
        joined("HERALD_APP_KEY", kept(17)),
        Err("HERALD_APP_KEY is kept in more than 16 pieces".to_owned())
    );
    assert_eq!(
        joined("HERALD_APP_KEY", |key| Ok(
            (key == "herald_app_key.1").then(|| vec![0xff])
        )),
        Err("the pieces of HERALD_APP_KEY do not join into UTF-8 text".to_owned())
    );
    assert_eq!(
        joined("HERALD_APP_KEY", |_| Err(
            "the store did not answer".to_owned()
        )),
        Err("the store did not answer".to_owned())
    );
    let mut last = String::new();
    let _ = joined("HERALD_APP_KEY", |key| {
        key.clone_into(&mut last);
        Ok((key != "herald_app_key.17").then(Vec::new))
    });
    assert_eq!(last, "herald_app_key.17");
}

#[test]
fn a_value_is_written_in_pieces_of_at_most_a_kilobyte_and_every_later_key_is_deleted() {
    let value = "a".repeat(PIECE * 2 + 1);
    let steps = written("HERALD_APP_KEY", &value).unwrap();
    let set: Vec<(&str, usize)> = steps
        .iter()
        .filter_map(|step| match step {
            Step::Set(key, piece) => Some((key.as_str(), piece.len())),
            Step::Delete(_) => None,
        })
        .collect();
    assert_eq!(
        set,
        [
            ("herald_app_key.1", PIECE),
            ("herald_app_key.2", PIECE),
            ("herald_app_key.3", 1)
        ]
    );
    let deleted: Vec<String> = (4..=17).map(|index| key("HERALD_APP_KEY", index)).collect();
    assert_eq!(
        steps.get(3..),
        Some(
            deleted
                .into_iter()
                .map(Step::Delete)
                .collect::<Vec<_>>()
                .as_slice()
        )
    );
    assert_eq!(read(&applied(Vec::new(), &steps)), Ok(Some(value)));
}

#[test]
fn a_shorter_value_written_over_a_longer_one_leaves_nothing_of_it() {
    let longer = "l".repeat(PIECE * MOST);
    let store = applied(Vec::new(), &written("HERALD_APP_KEY", &longer).unwrap());
    assert_eq!(store.len(), MOST);
    assert_eq!(read(&store), Ok(Some(longer)));
    let store = applied(store, &written("HERALD_APP_KEY", "short").unwrap());
    assert_eq!(store, [("herald_app_key.1".to_owned(), b"short".to_vec())]);
    assert_eq!(read(&store), Ok(Some("short".to_owned())));
}

#[test]
fn a_value_split_inside_a_character_joins_whole() {
    let value = format!("{}é", "a".repeat(PIECE - 1));
    let steps = written("HERALD_APP_KEY", &value).unwrap();
    assert!(matches!(steps.first(), Some(Step::Set(_, piece)) if piece.len() == PIECE));
    assert_eq!(read(&applied(Vec::new(), &steps)), Ok(Some(value)));
}

#[test]
fn an_empty_value_or_one_longer_than_the_pieces_hold_is_refused() {
    assert_eq!(
        written("HERALD_APP_KEY", ""),
        Err("HERALD_APP_KEY is given no value".to_owned())
    );
    assert_eq!(
        written("HERALD_APP_KEY", &"a".repeat(PIECE * MOST + 1)),
        Err(
            "HERALD_APP_KEY would need 17 pieces; a secret is kept in at most 16 of 1024 bytes"
                .to_owned()
        )
    );
}

#[test]
fn removing_a_secret_deletes_every_key_it_may_be_kept_under() {
    let removed = removed("HERALD_APP_KEY");
    let keys: Vec<String> = (1..=17).map(|index| key("HERALD_APP_KEY", index)).collect();
    assert_eq!(
        removed,
        keys.into_iter().map(Step::Delete).collect::<Vec<_>>()
    );
    let store = applied(
        Vec::new(),
        &written("HERALD_APP_KEY", &"r".repeat(PIECE * MOST)).unwrap(),
    );
    assert_eq!(applied(store, &removed), Vec::new());
}
