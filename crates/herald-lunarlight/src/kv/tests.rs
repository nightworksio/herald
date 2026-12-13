use std::future::{Future, ready};
use std::sync::Mutex;

use pollster::block_on;

use super::*;

/// A Lunarlight store that answers each call as it was told to, and keeps
/// what it was asked.
#[derive(Default)]
struct Told {
    asked: Mutex<Vec<String>>,
    failing: bool,
}

impl Told {
    fn answer<T>(&self, asked: String, answer: T) -> Result<T, lunarlight_store::StoreError> {
        self.asked.lock().unwrap().push(asked);
        if self.failing {
            return Err(lunarlight_store::StoreError::unavailable(
                "the KV store herald: gone",
            ));
        }
        Ok(answer)
    }
}

impl lunarlight_store::Kv for Told {
    fn get(
        &self,
        key: &[String],
    ) -> impl Future<
        Output = Result<Option<lunarlight_store::Stamped>, lunarlight_store::StoreError>,
    > + Send {
        let stamped = lunarlight_store::Stamped {
            value: b"v".to_vec(),
            versionstamp: lunarlight_store::Versionstamp("7".to_owned()),
        };
        ready(self.answer(format!("get {}", key.join("/")), Some(stamped)))
    }

    fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<lunarlight_store::Versionstamp>,
    ) -> impl Future<
        Output = Result<Option<lunarlight_store::Versionstamp>, lunarlight_store::StoreError>,
    > + Send {
        let asked = format!("set {} {value:?} {expected:?}", key.join("/"));
        ready(self.answer(asked, Some(lunarlight_store::Versionstamp("8".to_owned()))))
    }

    fn delete_if(
        &self,
        key: &[String],
        expected: lunarlight_store::Versionstamp,
    ) -> impl Future<Output = Result<bool, lunarlight_store::StoreError>> + Send {
        ready(self.answer(format!("delete {} {expected:?}", key.join("/")), true))
    }

    fn list(
        &self,
        prefix: &[String],
    ) -> impl Future<Output = Result<Vec<lunarlight_store::Pair>, lunarlight_store::StoreError>> + Send
    {
        let pair = lunarlight_store::Pair {
            key: vec!["a".to_owned(), "b".to_owned()],
            value: b"v".to_vec(),
        };
        ready(self.answer(format!("list {}", prefix.join("/")), vec![pair]))
    }
}

fn key() -> Vec<String> {
    vec!["a".to_owned(), "b".to_owned()]
}

#[test]
fn a_lunarlight_store_answers_each_call_as_herald_s_store_answers_it() {
    let store = Herald(Told::default());
    assert_eq!(
        block_on(store.get(&key())),
        Ok(Some(Stamped {
            value: b"v".to_vec(),
            versionstamp: Versionstamp("7".to_owned()),
        }))
    );
    assert_eq!(
        block_on(store.set_if(&key(), b"w".to_vec(), Some(Versionstamp("7".to_owned())))),
        Ok(Some(Versionstamp("8".to_owned())))
    );
    assert_eq!(
        block_on(store.delete_if(&key(), Versionstamp("8".to_owned()))),
        Ok(true)
    );
    assert_eq!(
        block_on(store.list(&["a".to_owned()])),
        Ok(vec![Pair {
            key: key(),
            value: b"v".to_vec(),
        }])
    );
    assert_eq!(
        *store.0.asked.lock().unwrap(),
        [
            "get a/b",
            "set a/b [119] Some(Versionstamp(\"7\"))",
            "delete a/b Versionstamp(\"8\")",
            "list a",
        ]
    );
}

#[test]
fn a_lunarlight_store_s_failure_is_herald_s_for_its_reason() {
    let store = Herald(Told {
        failing: true,
        ..Told::default()
    });
    let gone = Some(KvError::unavailable("the KV store herald: gone"));
    assert_eq!(block_on(store.get(&key())).err(), gone);
    assert_eq!(block_on(store.set_if(&key(), Vec::new(), None)).err(), gone);
    assert_eq!(
        block_on(store.delete_if(&key(), Versionstamp(String::new()))).err(),
        gone
    );
    assert_eq!(block_on(store.list(&key())).err(), gone);
}
