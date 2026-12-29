//! SQL dump generation for SQLite connections.

use super::{Handle, RawError};
use rusqlite::Connection;

/// Produces a Python-compatible SQLite SQL dump.
pub(crate) fn iterdump(handle: &Handle) -> Result<Vec<String>, RawError> {
    handle.with_conn(|conn| {
        let mut out = Vec::new();
        if needs_foreign_keys_off(conn)? {
            out.push("PRAGMA foreign_keys=OFF;".into());
        }
        out.push("BEGIN TRANSACTION;".into());

        let mut sequence = Vec::new();
        let writable = dump_tables(conn, &mut out, &mut sequence)?;
        dump_objects(conn, &mut out)?;
        if writable {
            out.push("PRAGMA writable_schema=RESET;".into());
        }

        out.extend(sequence);
        out.push("COMMIT;".into());
        Ok(out)
    })
}

/// Reports whether the dump should temporarily disable foreign key checks.
fn needs_foreign_keys_off(conn: &Connection) -> Result<bool, RawError> {
    let foreign: i64 =
        conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0)).map_err(RawError::from)?;
    let violation =
        conn.prepare("PRAGMA foreign_key_check").and_then(|mut s| s.exists([])).unwrap_or(false);
    Ok(foreign != 0 || violation)
}

/// Dumps user tables, returning whether `writable_schema` was enabled.
fn dump_tables(
    conn: &Connection,
    out: &mut Vec<String>,
    sequence: &mut Vec<String>,
) -> Result<bool, RawError> {
    let sql = "SELECT \"name\", \"sql\" FROM \"sqlite_master\" \
               WHERE \"sql\" IS NOT NULL AND \"type\" = 'table' ORDER BY \"name\"";
    let mut stmt = conn.prepare(sql).map_err(RawError::from)?;
    let tables = stmt
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))
        .map_err(RawError::from)?;

    let mut writable = false;
    for table in tables {
        let (name, create_sql) = table.map_err(RawError::from)?;
        if dump_table_header(conn, &name, &create_sql, &mut writable, out, sequence)? {
            dump_rows(conn, &name, out)?;
        }
    }
    Ok(writable)
}

/// Emits one table's schema entry and returns whether its rows should be dumped.
fn dump_table_header(
    conn: &Connection,
    name: &str,
    create_sql: &str,
    writable: &mut bool,
    out: &mut Vec<String>,
    sequence: &mut Vec<String>,
) -> Result<bool, RawError> {
    if name == "sqlite_sequence" {
        dump_sequence_rows(conn, sequence)?;
        return Ok(false);
    }
    if name == "sqlite_stat1" {
        out.push("ANALYZE \"sqlite_master\";".into());
        return Ok(true);
    }
    if name.starts_with("sqlite_") {
        return Ok(false);
    }

    if create_sql.starts_with("CREATE VIRTUAL TABLE") {
        push_virtual_table(name, create_sql, writable, out);
        return Ok(false);
    }
    out.push(format!("{create_sql};"));
    Ok(true)
}

/// Appends the `writable_schema` entry for a virtual table.
fn push_virtual_table(name: &str, sql: &str, writable: &mut bool, out: &mut Vec<String>) {
    if !*writable {
        out.push("PRAGMA writable_schema=ON;".into());
        *writable = true;
    }
    out.push(format!(
        "INSERT INTO sqlite_master(type,name,tbl_name,rootpage,sql)\
         VALUES('table',{0},{0},0,{1});",
        quote_value(name),
        quote_value(sql)
    ));
}

/// Dumps non-generated rows from a table using SQLite's native `quote()` function.
fn dump_rows(conn: &Connection, name: &str, out: &mut Vec<String>) -> Result<(), RawError> {
    let ident = quote_identifier(name);
    let mut info = conn.prepare(&format!("PRAGMA table_info({ident})")).map_err(RawError::from)?;
    let cols = info
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(RawError::from)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(RawError::from)?;
    if cols.is_empty() {
        return Ok(());
    }

    let expr = cols
        .iter()
        .map(|col| format!("quote({})", quote_identifier(col)))
        .collect::<Vec<_>>()
        .join(",");
    let mut rows = conn.prepare(&format!("SELECT {expr} FROM {ident}")).map_err(RawError::from)?;

    let mapped = rows
        .query_map([], |row| {
            let mut values = Vec::with_capacity(cols.len());
            for index in 0..cols.len() {
                values.push(row.get::<_, String>(index)?);
            }
            Ok(values.join(","))
        })
        .map_err(RawError::from)?;

    for row in mapped {
        out.push(format!("INSERT INTO {ident} VALUES({});", row.map_err(RawError::from)?));
    }
    Ok(())
}

/// Collects `AUTOINCREMENT` sequence rows to emit at the end of the dump.
fn dump_sequence_rows(conn: &Connection, out: &mut Vec<String>) -> Result<(), RawError> {
    out.push("DELETE FROM \"sqlite_sequence\";".into());
    let mut stmt = conn
        .prepare("SELECT name, seq FROM sqlite_sequence ORDER BY name")
        .map_err(RawError::from)?;
    let rows = stmt
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))
        .map_err(RawError::from)?;

    for row in rows {
        let (name, seq) = row.map_err(RawError::from)?;
        let quoted = quote_value(&name);
        out.push(format!("INSERT INTO \"sqlite_sequence\" VALUES({quoted},{seq});"));
    }
    Ok(())
}

/// Dumps indexes, triggers, and views.
fn dump_objects(conn: &Connection, out: &mut Vec<String>) -> Result<(), RawError> {
    let sql = "SELECT sql FROM sqlite_master \
               WHERE type IN ('index','trigger','view') AND sql IS NOT NULL ORDER BY rowid";
    let mut stmt = conn.prepare(sql).map_err(RawError::from)?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0)).map_err(RawError::from)?;

    for row in rows {
        out.push(format!("{};", row.map_err(RawError::from)?));
    }
    Ok(())
}

/// Quotes a SQLite identifier.
fn quote_identifier(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

/// Quotes a SQL string value.
fn quote_value(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}
