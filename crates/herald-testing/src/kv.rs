use std::collections::BTreeMap;
use std::sync::Mutex;

use lunarlight_store::{Kv, Pair, Stamped, StoreError, Versionstamp};

use crate::lock;

/// A key-value store in memory, with versionstamps counting up from one.
#[derive(Debug, Default)]
pub struct FakeKv {
    state: Mutex<(u64, BTreeMap<Vec<String>, Stamped>)>,
}

impl Kv for FakeKv {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, StoreError> {
        Ok(lock(&self.state).1.get(key).cloned())
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, StoreError> {
        let mut state = lock(&self.state);
        let current = state.1.get(key).map(|stamped| stamped.versionstamp.clone());
        if current != expected {
            return Ok(None);
        }
        state.0 += 1;
        let versionstamp = Versionstamp(format!("{:020}", state.0));
        state.1.insert(
            key.to_vec(),
            Stamped {
                value,
                versionstamp: versionstamp.clone(),
            },
        );
        Ok(Some(versionstamp))
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, StoreError> {
        let mut state = lock(&self.state);
        if state.1.get(key).map(|stamped| &stamped.versionstamp) != Some(&expected) {
            return Ok(false);
        }
        state.1.remove(key);
        Ok(true)
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, StoreError> {
        Ok(lock(&self.state)
            .1
            .iter()
            .filter(|(key, _)| key.starts_with(prefix))
            .map(|(key, stamped)| Pair {
                key: key.clone(),
                value: stamped.value.clone(),
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| (*part).to_owned()).collect()
    }

    #[test]
    fn a_value_is_set_only_against_its_current_versionstamp() {
        let kv = FakeKv::default();
        let first = pollster::block_on(kv.set_if(&key(&["a"]), b"1".to_vec(), None)).unwrap();
        assert!(first.is_some());
        assert_eq!(
            pollster::block_on(kv.set_if(&key(&["a"]), b"2".to_vec(), None)).unwrap(),
            None
        );
        let second =
            pollster::block_on(kv.set_if(&key(&["a"]), b"2".to_vec(), first.clone())).unwrap();
        assert!(second.is_some() && second != first);
        let stamped = pollster::block_on(kv.get(&key(&["a"]))).unwrap().unwrap();
        assert_eq!(
            (stamped.value, Some(stamped.versionstamp)),
            (b"2".to_vec(), second)
        );
    }

    #[test]
    fn keys_are_listed_by_prefix_and_deleted_against_their_versionstamp() {
        let kv = FakeKv::default();
        for parts in [&["p", "1"][..], &["p", "2"], &["q", "1"]] {
            pollster::block_on(kv.set_if(&key(parts), parts.concat().into_bytes(), None)).unwrap();
        }
        let listed = pollster::block_on(kv.list(&key(&["p"]))).unwrap();
        assert_eq!(
            listed
                .iter()
                .map(|pair| pair.key.clone())
                .collect::<Vec<_>>(),
            [key(&["p", "1"]), key(&["p", "2"])]
        );
        let stamped = pollster::block_on(kv.get(&key(&["p", "1"])))
            .unwrap()
            .unwrap();
        let stale = Versionstamp("stale".to_owned());
        assert!(!pollster::block_on(kv.delete_if(&key(&["p", "1"]), stale)).unwrap());
        assert!(
            pollster::block_on(kv.delete_if(&key(&["p", "1"]), stamped.versionstamp.clone()))
                .unwrap()
        );
        assert!(
            !pollster::block_on(kv.delete_if(&key(&["p", "1"]), stamped.versionstamp)).unwrap()
        );
        assert_eq!(pollster::block_on(kv.get(&key(&["p", "1"]))).unwrap(), None);
        assert_eq!(pollster::block_on(kv.list(&key(&["p"]))).unwrap().len(), 1);
    }
}
