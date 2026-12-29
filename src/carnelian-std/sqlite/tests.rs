//! Unit tests for the SQLite runtime.

use super::{complete_statement, connect, ErrorKind, RawValue};

#[test]
fn statement_completion_uses_sqlite_parser() {
    assert!(complete_statement("SELECT 1;"));
    assert!(!complete_statement(
        "CREATE TRIGGER t AFTER INSERT ON x BEGIN INSERT INTO y VALUES (1);"
    ));
    assert!(!complete_statement("SELECT 'unterminated;"));
}

#[test]
fn foreign_keys_default_off_and_extreme_timeouts_do_not_panic() {
    let handle = connect(":memory:", 3_000_000.0, Some(""), false).unwrap();
    handle.set_busy_timeout(1e300).unwrap();
    assert_eq!(handle.isolation_level().unwrap(), Some(String::new()));

    let cursor = handle.cursor().unwrap();
    cursor.execute("PRAGMA foreign_keys", &[]).unwrap();
    assert_eq!(cursor.fetchall().unwrap()[0].values, vec![RawValue::Int(0)]);

    handle.close();
    assert_eq!(handle.isolation_level().unwrap_err().kind, ErrorKind::Programming);
}

#[test]
fn uri_flag_controls_uri_parsing() {
    let memory_uri = "file:carnelian_uri_check?mode=memory&cache=shared";
    let handle = connect(memory_uri, 5.0, None, true).unwrap();
    let cur = handle.cursor().unwrap();
    cur.execute("CREATE TABLE u (x INTEGER)", &[]).unwrap();
    cur.execute("INSERT INTO u VALUES (7)", &[]).unwrap();

    #[cfg(unix)]
    {
        /// Removes the temporary literal file even if an assertion fails.
        struct RemoveOnDrop(String);
        impl Drop for RemoveOnDrop {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }

        let name = format!("file:crn_uri_false_{}?mode=memory", std::process::id());
        let _guard = RemoveOnDrop(name.clone());
        let plain = connect(&name, 5.0, None, false).unwrap();
        let pcur = plain.cursor().unwrap();
        pcur.execute("CREATE TABLE p (x INTEGER)", &[]).unwrap();
        plain.close();
        assert!(std::path::Path::new(&name).exists());
    }
}

#[test]
fn error_categories_codes_and_clean_messages_match_python() {
    let handle = connect(":memory:", 5.0, None, false).unwrap();
    let cur = handle.cursor().unwrap();

    let syntax = cur.execute("selec 1", &[]).unwrap_err();
    assert_eq!(syntax.kind, ErrorKind::Operational);
    assert_eq!(syntax.code, 1);
    assert!(!syntax.message.contains("at offset"));

    cur.execute("CREATE TABLE t (id INTEGER PRIMARY KEY, u TEXT UNIQUE)", &[]).unwrap();
    cur.execute("INSERT INTO t VALUES (1, 'a')", &[]).unwrap();
    let dup = cur.execute("INSERT INTO t VALUES (2, 'a')", &[]).unwrap_err();
    assert_eq!(dup.kind, ErrorKind::Integrity);
    let bad_type = cur.execute("INSERT INTO t VALUES ('bad', 'b')", &[]).unwrap_err();
    assert_eq!(bad_type.kind, ErrorKind::Integrity);
    let bad_utf8 = cur.execute("SELECT CAST(X'FF' AS TEXT)", &[]).unwrap_err();
    assert_eq!(bad_utf8.kind, ErrorKind::Operational);

    let multi = cur.execute("CREATE TABLE z1 (x); INSERT INTO z1 VALUES (1)", &[]).unwrap_err();
    assert_eq!(multi.kind, ErrorKind::Programming);
    assert_eq!(cur.execute("SELECT 1\0 garbage", &[]).unwrap_err().kind, ErrorKind::Programming);
    assert_eq!(cur.executescript("SELECT 1;\0").unwrap_err().kind, ErrorKind::Programming);

    let unnamed = cur.execute_named("SELECT ?", &[("x".into(), RawValue::Int(1))]).unwrap_err();
    assert_eq!(unnamed.kind, ErrorKind::Programming);
    assert!(unnamed.message.contains("has no name"));
}

#[test]
fn backup_defaults_pages_and_concurrent_opposite_order() {
    let a = connect(":memory:", 5.0, None, false).unwrap();
    let b = connect(":memory:", 5.0, None, false).unwrap();
    let ca = a.cursor().unwrap();
    ca.execute("CREATE TABLE t (v INTEGER)", &[]).unwrap();
    ca.execute("INSERT INTO t VALUES (42)", &[]).unwrap();

    a.backup(&b, -1, "main", 0.0).unwrap();
    let cb = b.cursor().unwrap();
    cb.execute("SELECT v FROM t", &[]).unwrap();
    assert_eq!(cb.fetchall().unwrap()[0].values, vec![RawValue::Int(42)]);

    let c = connect(":memory:", 5.0, None, false).unwrap();
    a.backup(&c, 1, "main", 0.0).unwrap();
    let cc = c.cursor().unwrap();
    cc.execute("SELECT v FROM t", &[]).unwrap();
    assert_eq!(cc.fetchall().unwrap()[0].values, vec![RawValue::Int(42)]);

    let (a2, b2) = (a.clone(), b.clone());
    let t1 = std::thread::spawn(move || a2.backup(&b2, -1, "main", 0.0).unwrap());
    let t2 = std::thread::spawn(move || b.backup(&a, -1, "main", 0.0).unwrap());
    t1.join().unwrap();
    t2.join().unwrap();
}

#[test]
fn backup_rejects_uncommitted_writes_instead_of_hanging() {
    let src = connect(":memory:", 5.0, Some(""), false).unwrap();
    let dst = connect(":memory:", 5.0, None, false).unwrap();
    let cur = src.cursor().unwrap();
    cur.execute("CREATE TABLE t (v INTEGER)", &[]).unwrap();
    cur.execute("INSERT INTO t VALUES (1)", &[]).unwrap();

    let err = src.backup(&dst, -1, "main", 0.0).unwrap_err();
    assert_eq!(err.kind, ErrorKind::Programming);
    src.commit().unwrap();
    src.backup(&dst, -1, "main", 0.0).unwrap();

    let unknown = src.backup(&dst, -1, "nope", 0.0).unwrap_err();
    assert_eq!(unknown.kind, ErrorKind::Operational);
    assert_eq!(unknown.code, 1);
}

#[test]
fn iterdump_handles_sqlite_prefix_infinities_generated_fts5_and_view_triggers() {
    let src = connect(":memory:", 5.0, None, false).unwrap();
    let cur = src.cursor().unwrap();
    cur.execute("CREATE TABLE sqlitedata (x INTEGER)", &[]).unwrap();
    cur.execute("INSERT INTO sqlitedata VALUES (9)", &[]).unwrap();
    cur.execute("CREATE TABLE g (a INT, b INT GENERATED ALWAYS AS (a * 2) STORED, c REAL)", &[])
        .unwrap();

    let vals = [
        RawValue::Int(3),
        RawValue::Float(f64::INFINITY),
        RawValue::Int(4),
        RawValue::Float(f64::NEG_INFINITY),
    ];
    cur.execute("INSERT INTO g(a, c) VALUES (?, ?), (?, ?)", &vals).unwrap();
    cur.execute("CREATE VIRTUAL TABLE docs USING fts5(body)", &[]).unwrap();
    cur.execute("INSERT INTO docs VALUES ('hello world')", &[]).unwrap();

    cur.execute("CREATE VIEW z_view AS SELECT x FROM sqlitedata", &[]).unwrap();
    let tr = "CREATE TRIGGER a_tr INSTEAD OF INSERT ON z_view \
              BEGIN INSERT INTO sqlitedata VALUES (new.x); END";
    cur.execute(tr, &[]).unwrap();

    let dump = src.iterdump().unwrap();
    let dst = connect(":memory:", 5.0, None, false).unwrap();
    let dcur = dst.cursor().unwrap();
    dcur.executescript(&dump.join("\n")).unwrap();
    dcur.execute("SELECT x FROM sqlitedata", &[]).unwrap();
    assert_eq!(dcur.fetchall().unwrap()[0].values, vec![RawValue::Int(9)]);

    dcur.execute("SELECT body FROM docs", &[]).unwrap();
    assert_eq!(dcur.fetchall().unwrap()[0].values, vec![RawValue::Text("hello world".into())]);

    dcur.execute("SELECT a, b, c FROM g ORDER BY a", &[]).unwrap();
    let rows = dcur.fetchall().unwrap();
    let expected = vec![RawValue::Int(3), RawValue::Int(6), RawValue::Float(f64::INFINITY)];
    assert_eq!(rows[0].values, expected);
    assert_eq!(rows[1].values[2], RawValue::Float(f64::NEG_INFINITY));
}

#[test]
fn cursor_state_returning_triggers_ddl_semicolon_and_bindings() {
    let handle = connect(":memory:", 5.0, Some(""), false).unwrap();
    let cur = handle.cursor().unwrap();
    cur.execute(";", &[]).unwrap();
    assert_eq!(cur.rowcount(), -1);
    assert!(cur.fetchall().unwrap().is_empty());
    for sql in ["; select 1", ";;select 1;", "-- c\n;\nselect 1"] {
        cur.execute(sql, &[]).unwrap();
        assert_eq!(cur.fetchall().unwrap()[0].values, vec![RawValue::Int(1)]);
    }

    cur.execute("CREATE TABLE t (id INTEGER PRIMARY KEY, v TEXT)", &[]).unwrap();
    cur.execute("CREATE TABLE log (x INT)", &[]).unwrap();
    let trigger = "CREATE TRIGGER tr AFTER INSERT ON t \
                   BEGIN INSERT INTO log VALUES (new.id); END";
    cur.execute(trigger, &[]).unwrap();
    cur.execute("INSERT INTO t(v) VALUES ('a') RETURNING id", &[]).unwrap();
    assert_eq!(cur.rowcount(), 1);
    assert_eq!(cur.fetchall().unwrap()[0].values, vec![RawValue::Int(1)]);

    cur.execute("SELECT ?1", &[RawValue::Int(5)]).unwrap();
    assert_eq!(cur.fetchall().unwrap()[0].values, vec![RawValue::Int(5)]);
    assert!(cur.execute("SELECT :x", &[RawValue::Int(5)]).is_err());
    assert!(cur.fetchall().unwrap().is_empty());
    assert_eq!(cur.description(), None);
    assert_eq!(cur.rowcount(), -1);
    assert_eq!(cur.lastrowid(), Some(1));

    let batches = [vec![RawValue::Text("b".into())], vec![RawValue::Text("c".into())]];
    cur.executemany("INSERT INTO t(v) VALUES (?)", &batches).unwrap();
    assert_eq!(cur.rowcount(), 2);
    assert_eq!(cur.lastrowid(), Some(1));

    cur.execute("SELECT 99", &[]).unwrap();
    assert!(cur.executemany("SELECT 1", &[vec![]]).is_err());
    assert!(cur.fetchall().unwrap().is_empty());
    assert_eq!(cur.description(), None);
    assert_eq!(cur.rowcount(), -1);

    let ret = [vec![RawValue::Text("d".into())]];
    cur.executemany("INSERT INTO t(v) VALUES (?) RETURNING id", &ret).unwrap();
    assert_eq!(cur.rowcount(), 1);
    cur.executemany("CREATE TABLE IF NOT EXISTS z (x INT)", &[vec![]]).unwrap();
    assert_eq!(cur.rowcount(), -1);

    cur.execute("SELECT 1 UNION ALL SELECT 2", &[]).unwrap();
    assert_eq!(cur.fetchone().unwrap().unwrap().values, vec![RawValue::Int(1)]);
    cur.executescript("CREATE TABLE u (x INT);").unwrap();
    assert_eq!(cur.rowcount(), -1);
    assert_eq!(cur.fetchall().unwrap()[0].values, vec![RawValue::Int(2)]);
}

#[test]
fn named_batches_and_value_kinds_round_trip() {
    let handle = connect(":memory:", 5.0, None, false).unwrap();
    let cur = handle.cursor().unwrap();
    cur.execute("CREATE TABLE t (a, b, c, d, e)", &[]).unwrap();
    cur.executemany_named(
        "INSERT INTO t(a, b) VALUES (:a, :b)",
        &[
            vec![("b".into(), RawValue::Int(2)), ("a".into(), RawValue::Int(1))],
            vec![(":b".into(), RawValue::Int(4)), (":a".into(), RawValue::Int(3))],
        ],
    )
    .unwrap();

    cur.execute("SELECT a, b FROM t ORDER BY a", &[]).unwrap();
    let rows = cur.fetchall().unwrap();
    assert_eq!(rows[0].values, vec![RawValue::Int(1), RawValue::Int(2)]);
    assert_eq!(rows[1].values, vec![RawValue::Int(3), RawValue::Int(4)]);

    let all = [
        RawValue::Null,
        RawValue::Int(4),
        RawValue::Float(2.5),
        RawValue::Text("text".into()),
        RawValue::Blob(vec![1, 2]),
    ];
    cur.execute("INSERT INTO t VALUES (?, ?, ?, ?, ?)", &all).unwrap();
    cur.execute("SELECT * FROM t WHERE a IS NULL", &[]).unwrap();
    assert_eq!(cur.fetchall().unwrap()[0].values, all);
}
