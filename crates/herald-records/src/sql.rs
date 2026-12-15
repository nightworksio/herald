use herald_ports::{RecordOptions, StoreError};
use lunarlight_store::{Answer, Dialect, Sql, Statement, Value};

use crate::record_store::RecordStore;
use crate::records::{Blob, RecordBackend, Wrote};

/// The layout of the tables this herald keeps records in.
pub const LAYOUT: i64 = 2;

/// The statement that lays out the table naming the layout.
const META: &str = "CREATE TABLE IF NOT EXISTS herald_meta (id INTEGER PRIMARY KEY CHECK (id = 1), layout BIGINT NOT NULL)";

/// The statement that reads the layout.
const LAID_OUT: &str = "SELECT layout FROM herald_meta";

/// The statements herald keeps its records with, as a database's dialect
/// writes each.
pub(crate) trait Statements: Copy {
    /// The table records are kept in, its paths ordered byte by byte so a
    /// directory is one range of them.
    fn records(self) -> &'static str;

    /// An expression the database evaluates to a new random epoch, 32 hex
    /// digits.
    fn epoch(self) -> &'static str;

    /// The statement that names the layout where nothing names one yet.
    fn laid(self) -> String;

    /// The statement that reads the record at a path.
    fn read(self) -> String;

    /// The statement that lists the paths within a range.
    fn listed(self) -> String;

    /// The statement that writes a record where its path holds none.
    fn made(self) -> String;

    /// The statement that replaces a record where it is still the one read.
    fn replaced(self) -> String;

    /// The statement that removes a record where it is still the one read.
    fn removed(self) -> String;

    /// The statement that reads the version a path holds.
    fn versioned(self) -> String;

    /// Every statement [`SqlRecords`] runs in it: the only ones a store
    /// endpoint takes (ADR-0119).
    fn statements(self) -> Vec<String>;
}

impl Statements for Dialect {
    fn records(self) -> &'static str {
        match self {
            Self::Sqlite => {
                "CREATE TABLE IF NOT EXISTS herald_records (path TEXT PRIMARY KEY, body TEXT NOT NULL, epoch TEXT NOT NULL, version BIGINT NOT NULL)"
            }
            Self::Postgres => {
                "CREATE TABLE IF NOT EXISTS herald_records (path TEXT COLLATE \"C\" PRIMARY KEY, body TEXT NOT NULL, epoch TEXT NOT NULL, version BIGINT NOT NULL)"
            }
        }
    }

    fn epoch(self) -> &'static str {
        match self {
            Self::Sqlite => "lower(hex(randomblob(16)))",
            Self::Postgres => "replace(gen_random_uuid()::text, '-', '')",
        }
    }

    fn laid(self) -> String {
        format!(
            "INSERT INTO herald_meta (id, layout) SELECT 1, {} WHERE NOT EXISTS (SELECT 1 FROM herald_meta) ON CONFLICT (id) DO NOTHING",
            self.at(1)
        )
    }

    fn read(self) -> String {
        format!(
            "SELECT body, epoch, version FROM herald_records WHERE path = {}",
            self.at(1)
        )
    }

    fn listed(self) -> String {
        format!(
            "SELECT path FROM herald_records WHERE path >= {} AND path < {} ORDER BY path",
            self.at(1),
            self.at(2)
        )
    }

    fn made(self) -> String {
        format!(
            "INSERT INTO herald_records (path, body, epoch, version) VALUES ({}, {}, {}, 1) ON CONFLICT (path) DO NOTHING",
            self.at(1),
            self.at(2),
            self.epoch()
        )
    }

    fn replaced(self) -> String {
        format!(
            "UPDATE herald_records SET body = {}, version = version + 1 WHERE path = {} AND epoch = {} AND version = {}",
            self.at(2),
            self.at(1),
            self.at(3),
            self.at(4)
        )
    }

    fn removed(self) -> String {
        format!(
            "DELETE FROM herald_records WHERE path = {} AND epoch = {} AND version = {}",
            self.at(1),
            self.at(2),
            self.at(3)
        )
    }

    fn versioned(self) -> String {
        format!(
            "SELECT version FROM herald_records WHERE path = {}",
            self.at(1)
        )
    }

    fn statements(self) -> Vec<String> {
        vec![
            META.to_owned(),
            self.laid(),
            self.records().to_owned(),
            LAID_OUT.to_owned(),
            self.read(),
            self.listed(),
            self.made(),
            self.replaced(),
            self.removed(),
            self.versioned(),
        ]
    }
}

/// A record's token: the epoch it drew when it was made, and how many
/// times it has been written since.
fn token(epoch: &str, version: i64) -> String {
    format!("{epoch}.{version}")
}

/// The epoch and the version a token names, where it names them.
fn parsed(token: &str) -> Option<(String, i64)> {
    let (epoch, version) = token.split_once('.')?;
    Some((epoch.to_owned(), version.parse().ok()?))
}

/// Records kept one row per path in a SQL database (ADR-0005). Each row
/// counts its own writes, under a random epoch it draws when it is made, so
/// a path removed and written again never takes an earlier token back.
#[derive(Debug)]
pub struct SqlRecords<S> {
    sql: S,
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

fn changed(answers: &[Answer], index: usize) -> u64 {
    answers.get(index).map_or(0, |answer| answer.changed)
}

fn rows(answers: Vec<Answer>, index: usize) -> Vec<Vec<Value>> {
    answers
        .into_iter()
        .nth(index)
        .map(|answer| answer.rows)
        .unwrap_or_default()
}

fn written(wrote: bool) -> Wrote {
    if wrote {
        Wrote::Written
    } else {
        Wrote::Conflict
    }
}

/// The store a SQL database keeps.
pub type SqlStore<S> = RecordStore<SqlRecords<S>>;

impl<S: Sql> SqlRecords<S> {
    /// The store kept in `sql`, in the dialect it speaks, with its tables
    /// made where they are missing, keeping its records as `options` say
    /// (ADR-0005).
    ///
    /// # Errors
    ///
    /// When the database cannot be reached, or a newer herald laid its
    /// tables out.
    pub async fn kept(sql: S, options: RecordOptions) -> Result<SqlStore<S>, StoreError> {
        Self::open(sql)
            .await
            .map(|records| RecordStore::new(records).with(options))
    }

    /// The records `sql` keeps, in the dialect it speaks, with their tables
    /// made where they are missing.
    ///
    /// # Errors
    ///
    /// When the database cannot be reached, or a newer herald laid its
    /// tables out.
    pub async fn open(sql: S) -> Result<Self, StoreError> {
        let dialect = sql.dialect();
        let records = Self { sql };
        let answers = records
            .run(vec![
                Statement::change(META, vec![]),
                Statement::change(dialect.laid(), vec![Value::Integer(LAYOUT)]),
                Statement::change(dialect.records(), vec![]),
                Statement::query(LAID_OUT, vec![]),
            ])
            .await?;
        match rows(answers, 3).as_slice() {
            [row] if row.as_slice() == [Value::Integer(LAYOUT)] => Ok(records),
            [row] if matches!(row.as_slice(), [Value::Integer(layout)] if *layout > LAYOUT) => {
                Err(StoreError::corrupt(
                    "a newer herald laid the database out; run that herald or a later one",
                ))
            }
            [row] if matches!(row.as_slice(), [Value::Integer(layout)] if *layout > 0) => {
                Err(StoreError::corrupt(
                    "a preview of herald laid the database out; give this herald an empty database",
                ))
            }
            _ => Err(StoreError::corrupt(
                "the database's herald_meta table is not herald's",
            )),
        }
    }

    async fn run(&self, statements: Vec<Statement>) -> Result<Vec<Answer>, StoreError> {
        self.sql
            .transaction(statements)
            .await
            .map_err(StoreError::from)
    }
}

impl<S: Sql> RecordBackend for SqlRecords<S> {
    async fn read(&self, path: &str) -> Result<Option<Blob>, StoreError> {
        let answers = self
            .run(vec![Statement::query(
                self.sql.dialect().read(),
                vec![text(path)],
            )])
            .await?;
        match rows(answers, 0).as_slice() {
            [] => Ok(None),
            [row] => match row.as_slice() {
                [
                    Value::Text(body),
                    Value::Text(epoch),
                    Value::Integer(version),
                ] => Ok(Some(Blob {
                    token: token(epoch, *version),
                    bytes: body.clone().into_bytes(),
                })),
                _ => Err(StoreError::corrupt(
                    "a record's row is not a body, an epoch and a version",
                )),
            },
            _ => Err(StoreError::corrupt("a path holds more than one record")),
        }
    }

    async fn list(&self, directory: &str) -> Result<Vec<String>, StoreError> {
        let answers = self
            .run(vec![Statement::query(
                self.sql.dialect().listed(),
                vec![
                    text(&format!("{directory}/")),
                    text(&format!("{directory}0")),
                ],
            )])
            .await?;
        rows(answers, 0)
            .into_iter()
            .map(|row| match row.as_slice() {
                [Value::Text(path)] => Ok(path.clone()),
                _ => Err(StoreError::corrupt("a record's path is not text")),
            })
            .collect()
    }

    async fn write(
        &self,
        path: &str,
        bytes: &[u8],
        replacing: Option<&str>,
    ) -> Result<Wrote, StoreError> {
        let body = std::str::from_utf8(bytes)
            .map_err(|_| StoreError::corrupt("a record is not UTF-8 text"))?;
        let statement = match replacing {
            None => Statement::change(self.sql.dialect().made(), vec![text(path), text(body)]),
            Some(replaced) => {
                let Some((epoch, version)) = parsed(replaced) else {
                    return Ok(Wrote::Conflict);
                };
                Statement::change(
                    self.sql.dialect().replaced(),
                    vec![
                        text(path),
                        text(body),
                        text(&epoch),
                        Value::Integer(version),
                    ],
                )
            }
        };
        let answers = self.run(vec![statement]).await?;
        Ok(written(changed(&answers, 0) == 1))
    }

    async fn remove(&self, path: &str, replacing: &str) -> Result<Wrote, StoreError> {
        let Some((epoch, version)) = parsed(replacing) else {
            return Ok(Wrote::Conflict);
        };
        let answers = self
            .run(vec![
                Statement::change(
                    self.sql.dialect().removed(),
                    vec![text(path), text(&epoch), Value::Integer(version)],
                ),
                Statement::query(self.sql.dialect().versioned(), vec![text(path)]),
            ])
            .await?;
        Ok(written(
            changed(&answers, 0) == 1 || rows(answers, 1).is_empty(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use herald_ports::{Held, Keeper as _};
    use herald_testing::ScriptedSql;

    use super::*;

    fn opened(dialect: Dialect) -> ScriptedSql {
        ScriptedSql::speaking(dialect).answering(Ok(vec![
            Answer::default(),
            Answer::default(),
            Answer::default(),
            Answer::rows(vec![vec![Value::Integer(LAYOUT)]]),
        ]))
    }

    #[test]
    fn a_database_that_cannot_be_reached_keeps_no_store_and_one_that_can_does() {
        let unreachable = ScriptedSql::default()
            .answering(Err(lunarlight_store::StoreError::unavailable("down")));
        assert_eq!(
            pollster::block_on(SqlRecords::kept(unreachable, RecordOptions::default())).err(),
            Some(StoreError::unavailable("down"))
        );
        let kept = pollster::block_on(SqlRecords::kept(
            opened(Dialect::Postgres),
            RecordOptions::default(),
        ))
        .unwrap();
        assert_eq!(Held::ALL.map(|held| kept.holds(held)), [true; 19]);
        assert!(!kept.writes_one_at_a_time());
    }

    #[test]
    fn a_store_kept_with_a_key_seals_its_records() {
        let sealed = pollster::block_on(SqlRecords::kept(
            opened(Dialect::Sqlite),
            RecordOptions {
                seal: Some(lunarlight_secret::Secret::named("HERALD_STORE_KEY", "k")),
                ..RecordOptions::default()
            },
        ))
        .unwrap();
        let unsealed = pollster::block_on(SqlRecords::kept(
            opened(Dialect::Sqlite),
            RecordOptions::default(),
        ))
        .unwrap();
        assert!(format!("{sealed:?}").contains("seal: Some("));
        assert!(format!("{unsealed:?}").contains("seal: None"));
    }

    fn written(dialect: Dialect) -> Vec<Vec<Statement>> {
        let sql = opened(dialect)
            .answering(Ok(vec![Answer::rows(Vec::new())]))
            .answering(Ok(vec![Answer::rows(Vec::new())]))
            .answering(Ok(vec![Answer::changed(1)]))
            .answering(Ok(vec![Answer::changed(1)]))
            .answering(Ok(vec![Answer::changed(1), Answer::rows(Vec::new())]));
        let records = pollster::block_on(SqlRecords::open(sql)).unwrap();
        pollster::block_on(async {
            records.read("ledger/a").await.unwrap();
            records.list("ledger").await.unwrap();
            records.write("ledger/a", b"{\"a\":1}", None).await.unwrap();
            records
                .write("ledger/a", b"{}", Some("0f3a.4"))
                .await
                .unwrap();
            records.remove("ledger/a", "0f3a.5").await.unwrap();
        });
        records.sql.sent()
    }

    #[test]
    fn each_statement_and_value_a_database_is_sent_is_as_herald_has_always_written_it() {
        let text = |value: &str| Value::Text(value.to_owned());
        for (dialect, at, path, epoch) in [
            (
                Dialect::Sqlite,
                ["?1", "?2", "?3", "?4"],
                "path TEXT PRIMARY KEY",
                "lower(hex(randomblob(16)))",
            ),
            (
                Dialect::Postgres,
                ["$1", "$2", "$3", "$4"],
                "path TEXT COLLATE \"C\" PRIMARY KEY",
                "replace(gen_random_uuid()::text, '-', '')",
            ),
        ] {
            let [one, two, three, four] = at;
            assert_eq!(
                written(dialect),
                [
                    vec![
                        Statement::change(
                            "CREATE TABLE IF NOT EXISTS herald_meta (id INTEGER PRIMARY KEY CHECK (id = 1), layout BIGINT NOT NULL)",
                            vec![]
                        ),
                        Statement::change(
                            format!(
                                "INSERT INTO herald_meta (id, layout) SELECT 1, {one} WHERE NOT EXISTS (SELECT 1 FROM herald_meta) ON CONFLICT (id) DO NOTHING"
                            ),
                            vec![Value::Integer(2)]
                        ),
                        Statement::change(
                            format!(
                                "CREATE TABLE IF NOT EXISTS herald_records ({path}, body TEXT NOT NULL, epoch TEXT NOT NULL, version BIGINT NOT NULL)"
                            ),
                            vec![]
                        ),
                        Statement::query("SELECT layout FROM herald_meta", vec![]),
                    ],
                    vec![Statement::query(
                        format!(
                            "SELECT body, epoch, version FROM herald_records WHERE path = {one}"
                        ),
                        vec![text("ledger/a")]
                    )],
                    vec![Statement::query(
                        format!(
                            "SELECT path FROM herald_records WHERE path >= {one} AND path < {two} ORDER BY path"
                        ),
                        vec![text("ledger/"), text("ledger0")]
                    )],
                    vec![Statement::change(
                        format!(
                            "INSERT INTO herald_records (path, body, epoch, version) VALUES ({one}, {two}, {epoch}, 1) ON CONFLICT (path) DO NOTHING"
                        ),
                        vec![text("ledger/a"), text("{\"a\":1}")]
                    )],
                    vec![Statement::change(
                        format!(
                            "UPDATE herald_records SET body = {two}, version = version + 1 WHERE path = {one} AND epoch = {three} AND version = {four}"
                        ),
                        vec![
                            text("ledger/a"),
                            text("{}"),
                            text("0f3a"),
                            Value::Integer(4)
                        ]
                    )],
                    vec![
                        Statement::change(
                            format!(
                                "DELETE FROM herald_records WHERE path = {one} AND epoch = {two} AND version = {three}"
                            ),
                            vec![text("ledger/a"), text("0f3a"), Value::Integer(5)]
                        ),
                        Statement::query(
                            format!("SELECT version FROM herald_records WHERE path = {one}"),
                            vec![text("ledger/a")]
                        ),
                    ],
                ],
                "{dialect:?}"
            );
        }
    }

    #[test]
    fn a_path_is_listed_removed_and_versioned_in_its_dialect_s_own_parameters() {
        for (dialect, [one, two, three]) in [
            (Dialect::Sqlite, ["?1", "?2", "?3"]),
            (Dialect::Postgres, ["$1", "$2", "$3"]),
        ] {
            assert_eq!(
                [dialect.listed(), dialect.removed(), dialect.versioned()],
                [
                    format!(
                        "SELECT path FROM herald_records WHERE path >= {one} AND path < {two} ORDER BY path"
                    ),
                    format!(
                        "DELETE FROM herald_records WHERE path = {one} AND epoch = {two} AND version = {three}"
                    ),
                    format!("SELECT version FROM herald_records WHERE path = {one}"),
                ],
                "{dialect:?}"
            );
        }
    }
}
