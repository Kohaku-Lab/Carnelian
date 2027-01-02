import re
import sqlite3
import sys
from collections.abc import Iterator
from contextlib import closing


type Commands = Iterator[tuple[int, list[str]]]

SCHEMA: str = """
PRAGMA foreign_keys = ON;
CREATE TABLE projects (
    name TEXT PRIMARY KEY NOT NULL
);
CREATE TABLE tasks (
    code TEXT PRIMARY KEY NOT NULL,
    project TEXT NOT NULL REFERENCES projects(name),
    priority INTEGER NOT NULL CHECK (priority BETWEEN 1 AND 5),
    assignee TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'in_progress', 'done')),
    title TEXT NOT NULL
);
CREATE INDEX by_project ON tasks(project, priority, code);
CREATE INDEX by_assignee ON tasks(assignee, priority, code) WHERE status <> 'done';
"""


class TaskError(Exception):
    pass


def require_project(db: sqlite3.Connection, name: str) -> None:
    row = db.execute("SELECT 1 FROM projects WHERE name = ?", (name,)).fetchone()
    if row is None:
        raise TaskError(f"unknown project {name}")


def mutate(db: sqlite3.Connection, words: list[str]) -> None:
    match words:
        case ["PROJECT", name]:
            try:
                db.execute("INSERT INTO projects(name) VALUES (?)", (name,))
            except sqlite3.IntegrityError as error:
                raise TaskError(f"duplicate project {name}") from error
        case ["TASK", code, project, raw, assignee, *title]:
            if not re.fullmatch(r"\+?0*[1-5]", raw):
                raise TaskError(f"invalid priority {raw}")
            require_project(db, project)
            try:
                db.execute(
                    "INSERT INTO tasks(code, project, priority, assignee, title) "
                    "VALUES (?, ?, ?, ?, ?)",
                    (code, project, int(raw[-1]), assignee, " ".join(title)),
                )
            except sqlite3.IntegrityError as error:
                raise TaskError(f"duplicate task {code}") from error
        case ["STATUS", code, status]:
            if status not in ("open", "in_progress", "done"):
                raise TaskError(f"invalid status {status}")
            cursor = db.execute("UPDATE tasks SET status = ? WHERE code = ?", (status, code))
            if cursor.rowcount == 0:
                raise TaskError(f"unknown task {code}")
        case ["DELETE", code]:
            cursor = db.execute("DELETE FROM tasks WHERE code = ?", (code,))
            if cursor.rowcount == 0:
                raise TaskError(f"unknown task {code}")
        case _:
            raise TaskError(f"invalid batch command {words[0]}")


def batch(db: sqlite3.Connection, commands: Commands) -> None:
    db.execute("BEGIN")
    count = 0
    for number, words in commands:
        if words[0] == "END":
            db.execute("COMMIT")
            print(f"BATCH COMMITTED {count}")
            return
        try:
            mutate(db, words)
        except TaskError as error:
            db.execute("ROLLBACK")
            print(f"BATCH ROLLBACK line {number}: {error}")
            for _, remaining in commands:
                if remaining[0] == "END":
                    break
            return
        count += 1


def list_project(db: sqlite3.Connection, name: str) -> None:
    require_project(db, name)
    rows = db.execute(
        "SELECT code, priority, status, assignee, title "
        "FROM tasks WHERE project = ? ORDER BY priority, code",
        (name,),
    ).fetchall()
    if not rows:
        print(f"LIST {name}: NONE")
        return
    print(f"LIST {name}:")
    for code, priority, status, assignee, title in rows:
        print(f"  {code} [P{priority}] ({status}) {assignee}: {title}")


def list_assignee(db: sqlite3.Connection, name: str) -> None:
    rows = db.execute(
        "SELECT code, project, priority, status, title "
        "FROM tasks WHERE assignee = ? AND status <> 'done' ORDER BY priority, code",
        (name,),
    ).fetchall()
    if not rows:
        print(f"ASSIGNEE {name}: NONE")
        return
    print(f"ASSIGNEE {name}:")
    for code, project, priority, status, title in rows:
        print(f"  {code} ({project}) [P{priority}] ({status}): {title}")


def summary(db: sqlite3.Connection) -> None:
    rows = db.execute(
        """
        SELECT p.name,
               COUNT(CASE WHEN t.status = 'open' THEN 1 END),
               COUNT(CASE WHEN t.status = 'in_progress' THEN 1 END),
               COUNT(CASE WHEN t.status = 'done' THEN 1 END),
               COUNT(t.code)
        FROM projects AS p LEFT JOIN tasks AS t ON p.name = t.project
        GROUP BY p.name ORDER BY p.name
        """
    ).fetchall()
    if not rows:
        print("SUMMARY: NONE")
        return
    print("SUMMARY:")
    for project, opened, active, done, total in rows:
        print(f"  {project}: open={opened} in_progress={active} done={done} total={total}")


def read_commands() -> Commands:
    for number, line in enumerate(sys.stdin, 1):
        words = line.split()
        if words and not words[0].startswith("#"):
            yield number, words


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    with closing(sqlite3.connect(":memory:", autocommit=True)) as db:
        db.executescript(SCHEMA)
        commands = read_commands()
        for number, words in commands:
            try:
                match words:
                    case ["BATCH"]:
                        batch(db, commands)
                    case ["LIST", project]:
                        list_project(db, project)
                    case ["ASSIGNEE", name]:
                        list_assignee(db, name)
                    case ["SUMMARY"]:
                        summary(db)
                    case _:
                        mutate(db, words)
            except TaskError as error:
                print(f"ERROR line {number}: {error}")


if __name__ == "__main__":
    main()
