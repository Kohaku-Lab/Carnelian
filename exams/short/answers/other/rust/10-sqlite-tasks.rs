use rusqlite::{params, Connection};
use std::error::Error;
use std::io;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const SCHEMA: &str = "
    PRAGMA foreign_keys = ON;
    CREATE TABLE projects (name TEXT PRIMARY KEY NOT NULL);
    CREATE TABLE tasks (
        code TEXT PRIMARY KEY NOT NULL,
        project TEXT NOT NULL REFERENCES projects(name),
        priority INTEGER NOT NULL CHECK (priority BETWEEN 1 AND 5),
        assignee TEXT NOT NULL,
        status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'in_progress', 'done')),
        title TEXT NOT NULL
    );
    CREATE INDEX by_project ON tasks(project, priority, code);
    CREATE INDEX by_assignee ON tasks(assignee, priority, code);
";

fn require_project(db: &Connection, project: &str) -> Result<()> {
    let exists: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM projects WHERE name = ?1)",
        params![project],
        |row| row.get(0),
    )?;
    if !exists {
        return Err(format!("unknown project {project}").into());
    }
    Ok(())
}

fn mutate(db: &Connection, words: &[&str]) -> Result<()> {
    match words[0] {
        "PROJECT" => {
            let name = words[1];
            let inserted = db.execute(
                "INSERT INTO projects(name) VALUES (?1) ON CONFLICT(name) DO NOTHING",
                params![name],
            )?;
            if inserted == 0 {
                return Err(format!("duplicate project {name}").into());
            }
        }
        "TASK" => {
            let code = words[1];
            let project = words[2];
            let priority = words[3].parse::<i64>().ok().filter(|n| (1..=5).contains(n))
                .ok_or_else(|| format!("invalid priority {}", words[3]))?;
            require_project(db, project)?;
            let title = words[5..].join(" ");
            let inserted = db.execute(
                "INSERT INTO tasks(code, project, priority, assignee, title)
                 VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(code) DO NOTHING",
                params![code, project, priority, words[4], title],
            )?;
            if inserted == 0 {
                return Err(format!("duplicate task {code}").into());
            }
        }
        "STATUS" => {
            let code = words[1];
            let status = words[2];
            if !matches!(status, "open" | "in_progress" | "done") {
                return Err(format!("invalid status {status}").into());
            }
            if db.execute("UPDATE tasks SET status = ?1 WHERE code = ?2", params![status, code])? == 0 {
                return Err(format!("unknown task {code}").into());
            }
        }
        "DELETE" => {
            let code = words[1];
            if db.execute("DELETE FROM tasks WHERE code = ?1", params![code])? == 0 {
                return Err(format!("unknown task {code}").into());
            }
        }
        cmd => return Err(format!("invalid batch command {cmd}").into()),
    }
    Ok(())
}

fn list(db: &Connection, cmd: &str, name: &str) -> Result<()> {
    let sql = if cmd == "LIST" {
        require_project(db, name)?;
        "SELECT code, priority, status, assignee, title FROM tasks
         WHERE project = ?1 ORDER BY priority, code"
    } else {
        "SELECT code, priority, status, project, title FROM tasks
         WHERE assignee = ?1 AND status <> 'done' ORDER BY priority, code"
    };
    let mut stmt = db.prepare(sql)?;
    let mut rows = stmt.query(params![name])?;
    let mut empty = true;
    while let Some(row) = rows.next()? {
        if empty {
            println!("{cmd} {name}:");
            empty = false;
        }
        let code: String = row.get(0)?;
        let priority: i64 = row.get(1)?;
        let status: String = row.get(2)?;
        let other: String = row.get(3)?;
        let title: String = row.get(4)?;
        if cmd == "LIST" {
            println!("  {code} [P{priority}] ({status}) {other}: {title}");
        } else {
            println!("  {code} ({other}) [P{priority}] ({status}): {title}");
        }
    }
    if empty {
        println!("{cmd} {name}: NONE");
    }
    Ok(())
}

fn summary(db: &Connection) -> Result<()> {
    let mut stmt = db.prepare(
        "SELECT p.name,
                COUNT(CASE WHEN t.status = 'open' THEN 1 END),
                COUNT(CASE WHEN t.status = 'in_progress' THEN 1 END),
                COUNT(CASE WHEN t.status = 'done' THEN 1 END),
                COUNT(t.code)
         FROM projects p LEFT JOIN tasks t ON t.project = p.name
         GROUP BY p.name ORDER BY p.name",
    )?;
    let mut rows = stmt.query([])?;
    let mut empty = true;
    while let Some(row) = rows.next()? {
        if empty {
            println!("SUMMARY:");
            empty = false;
        }
        let project: String = row.get(0)?;
        let open: i64 = row.get(1)?;
        let progress: i64 = row.get(2)?;
        let done: i64 = row.get(3)?;
        let total: i64 = row.get(4)?;
        println!("  {project}: open={open} in_progress={progress} done={done} total={total}");
    }
    if empty {
        println!("SUMMARY: NONE");
    }
    Ok(())
}

fn batch<'a>(db: &mut Connection, lines: &mut impl Iterator<Item = (usize, &'a str)>) -> Result<()> {
    let tx = db.transaction()?;
    let mut count = 0;
    while let Some((number, line)) = lines.next() {
        if line == "END" {
            tx.commit()?;
            println!("BATCH COMMITTED {count}");
            return Ok(());
        }
        let words: Vec<_> = line.split_whitespace().collect();
        if let Err(error) = mutate(&tx, &words) {
            tx.rollback()?;
            println!("BATCH ROLLBACK line {number}: {error}");
            for (_, skipped) in lines.by_ref() {
                if skipped == "END" {
                    break;
                }
            }
            return Ok(());
        }
        count += 1;
    }
    Err("unclosed batch".into())
}

fn main() -> Result<()> {
    let input = io::read_to_string(io::stdin())?;
    let mut db = Connection::open_in_memory()?;
    db.execute_batch(SCHEMA)?;
    let mut lines = input.lines().enumerate()
        .map(|(i, line)| (i + 1, line.trim()))
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'));
    while let Some((number, line)) = lines.next() {
        let words: Vec<_> = line.split_whitespace().collect();
        let result = match words[0] {
            "BATCH" => batch(&mut db, &mut lines),
            "LIST" | "ASSIGNEE" => list(&db, words[0], words[1]),
            "SUMMARY" => summary(&db),
            _ => mutate(&db, &words),
        };
        if let Err(error) = result {
            println!("ERROR line {number}: {error}");
        }
    }
    Ok(())
}
