use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub(crate) struct Written {
    commits: BTreeMap<String, String>,
    newest: Option<String>,
}

impl Written {
    pub(crate) fn read_at(&self, path: &str) -> Option<String> {
        self.commits.get(path).cloned()
    }

    pub(crate) fn listed_at(&self, directory: &str) -> Option<String> {
        let inside = format!("{directory}/");
        self.commits
            .keys()
            .any(|path| path.starts_with(&inside))
            .then(|| self.newest.clone())
            .flatten()
    }

    pub(crate) fn wrote(&mut self, path: &str, commit: Option<String>) {
        match commit {
            Some(commit) => {
                self.commits.insert(path.to_owned(), commit.clone());
                self.newest = Some(commit);
            }
            None => {
                self.commits.remove(path);
            }
        }
    }
}
