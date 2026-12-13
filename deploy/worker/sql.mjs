export function transacted(storage, statements) {
  const sql = storage.sql;
  const total = () => sql.exec("SELECT total_changes() AS total").one().total;
  return storage.transactionSync(() =>
    statements.map((statement) => {
      const before = total();
      const rows = sql.exec(statement.sql, ...statement.params).raw().toArray();
      const changed = total() === before ? 0 : sql.exec("SELECT changes() AS changed").one().changed;
      return { rows, changed };
    }),
  );
}
