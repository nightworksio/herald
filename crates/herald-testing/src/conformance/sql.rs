use lunarlight_store::{Answer, Dialect, EXACT_INTEGER, Sql, Statement, StoreError, Value};

use super::{Checks, Failure};

/// What the database `answered`, or the suite's failure for its error. The
/// names of the columns are left out: herald reads a row by its places, and a
/// database may name none.
fn answered(answered: Result<Vec<Answer>, StoreError>) -> Result<Vec<Answer>, Failure> {
    let answers = answered.map_err(|error| Failure(format!("the database failed: {error}")))?;
    let unnamed = |answer: Answer| Answer {
        names: Vec::new(),
        ..answer
    };
    Ok(answers.into_iter().map(unnamed).collect())
}

/// The table the suite makes, and drops again.
const TABLE: &str = "herald_conformance";

/// Text past ASCII, so a database that keeps bytes as another encoding
/// fails.
const TEXT: &str = "héraldé ✓";

/// Whether `sql`, whose statements name their parameters as its dialect
/// writes them, runs each transaction all or none, binds and reads back every kind
/// of value, and answers how many rows each statement changed and nothing
/// for one that changed none. Every database passes this suite over a
/// table named `herald_conformance` it may drop, and so does
/// [`crate::ScriptedSql`] scripted with the answers such a database gives.
///
/// # Errors
///
/// The first way the database fails, as a sentence.
pub async fn sql_conformance<S: Sql>(sql: &S) -> Result<(), Failure> {
    let mut checks = Checks::default();
    let [made, failed, counted, changing, dropped] = transactions(sql.dialect());
    let [making, counting, changes] = expected();
    let answers = answered(sql.transaction(made).await)?;
    checks.ensure(
        answers.get(..4) == making.get(..4),
        "a statement did not answer how many rows it changed, or answered for one that changed none",
    );
    checks.ensure(
        answers.get(4) == making.get(4),
        "a row was not read back with every value as it was bound",
    );
    checks.ensure(
        answers.len() == making.len(),
        "a transaction did not answer each of its statements",
    );
    checks.ensure(
        sql.transaction(failed).await.is_err(),
        "a transaction holding a statement the database refuses was not refused",
    );
    checks.ensure(
        answered(sql.transaction(counted).await)? == counting,
        "a transaction that was refused kept a statement it ran before the refusal",
    );
    checks.ensure(
        answered(sql.transaction(changing).await)? == changes,
        "an update or delete did not answer how many rows it changed",
    );
    answered(sql.transaction(dropped).await)?;
    checks.done()
}

fn transactions(dialect: Dialect) -> [Vec<Statement>; 5] {
    let at = |place| dialect.at(place);
    [
        vec![
            Statement::change(format!("DROP TABLE IF EXISTS {TABLE}"), vec![]),
            Statement::change(
                format!("CREATE TABLE {TABLE} (k BIGINT PRIMARY KEY, n BIGINT, t TEXT)"),
                vec![],
            ),
            Statement::change(
                format!(
                    "INSERT INTO {TABLE} (k, n, t) VALUES (1, {}, {}), (2, {}, {})",
                    at(1),
                    at(2),
                    at(3),
                    at(4)
                ),
                vec![
                    Value::Integer(EXACT_INTEGER),
                    Value::Text(TEXT.to_owned()),
                    Value::Integer(-EXACT_INTEGER),
                    Value::Null,
                ],
            ),
            Statement::change(format!("CREATE INDEX {TABLE}_n ON {TABLE} (n)"), vec![]),
            Statement::query(format!("SELECT k, n, t FROM {TABLE} ORDER BY k"), vec![]),
        ],
        vec![
            Statement::change(
                format!("INSERT INTO {TABLE} (k, n, t) VALUES (3, 3, 'kept?')"),
                vec![],
            ),
            Statement::change(
                format!("INSERT INTO {TABLE} (k, n, t) VALUES (1, 1, 'twice')"),
                vec![],
            ),
        ],
        vec![Statement::query(
            format!("SELECT count(*) FROM {TABLE}"),
            vec![],
        )],
        vec![
            Statement::change(
                format!("UPDATE {TABLE} SET t = {} WHERE n < {}", at(1), at(2)),
                vec![Value::Text("updated".to_owned()), Value::Integer(0)],
            ),
            Statement::change(format!("UPDATE {TABLE} SET t = 'none' WHERE k > 9"), vec![]),
            Statement::change(
                format!("DELETE FROM {TABLE} WHERE k = {}", at(1)),
                vec![Value::Integer(1)],
            ),
            Statement::query(
                format!("SELECT k, t FROM {TABLE} WHERE k > {}", at(1)),
                vec![Value::Integer(0)],
            ),
            Statement::query(format!("SELECT k FROM {TABLE} WHERE k > 9"), vec![]),
        ],
        vec![Statement::change(format!("DROP TABLE {TABLE}"), vec![])],
    ]
}

/// What a database passing the suite answers the transactions that make,
/// count and change its rows with.
fn expected() -> [Vec<Answer>; 3] {
    [
        vec![
            Answer::changed(0),
            Answer::changed(0),
            Answer::changed(2),
            Answer::changed(0),
            Answer::rows(vec![
                vec![
                    Value::Integer(1),
                    Value::Integer(EXACT_INTEGER),
                    Value::Text(TEXT.to_owned()),
                ],
                vec![
                    Value::Integer(2),
                    Value::Integer(-EXACT_INTEGER),
                    Value::Null,
                ],
            ]),
        ],
        vec![Answer::rows(vec![vec![Value::Integer(2)]])],
        vec![
            Answer::changed(1),
            Answer::changed(0),
            Answer::changed(1),
            Answer::rows(vec![vec![
                Value::Integer(2),
                Value::Text("updated".to_owned()),
            ]]),
            Answer::rows(Vec::new()),
        ],
    ]
}

#[cfg(test)]
mod tests;
