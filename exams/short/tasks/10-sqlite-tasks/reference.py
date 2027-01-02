import sqlite3
import sys

VALID_STATUSES = {"open", "in_progress", "done"}


def parse_int(text: str) -> int | None:
    s = text[1:] if text and text[0] in "+-" else text
    return int(text) if s and s.isascii() and s.isdigit() else None


class Tracker:
    def __init__(self) -> None:
        self.conn = sqlite3.connect(":memory:", isolation_level=None)
        self.conn.execute("PRAGMA foreign_keys = ON")
        self.conn.execute(
            "CREATE TABLE projects (id INTEGER PRIMARY KEY, name TEXT UNIQUE NOT NULL)"
        )
        self.conn.execute(
            "CREATE TABLE tasks ("
            "code TEXT PRIMARY KEY, "
            "project_id INTEGER NOT NULL REFERENCES projects(id), "
            "priority INTEGER NOT NULL, assignee TEXT NOT NULL, "
            "status TEXT NOT NULL, title TEXT NOT NULL)"
        )

    def mutate(self, toks: list[str]) -> str | None:
        cmd = toks[0]
        if cmd == "PROJECT":
            try:
                self.conn.execute("INSERT INTO projects (name) VALUES (?)", (toks[1],))
            except sqlite3.IntegrityError:
                return f"duplicate project {toks[1]}"
            return None
        if cmd == "TASK":
            code, proj, prio_s, assignee, title = toks[1], toks[2], toks[3], toks[4], " ".join(toks[5:])
            prio = parse_int(prio_s)
            if prio is None or not (1 <= prio <= 5):
                return f"invalid priority {prio_s}"
            row = self.conn.execute("SELECT id FROM projects WHERE name = ?", (proj,)).fetchone()
            if row is None:
                return f"unknown project {proj}"
            try:
                self.conn.execute(
                    "INSERT INTO tasks (code, project_id, priority, assignee, status, title) "
                    "VALUES (?, ?, ?, ?, 'open', ?)",
                    (code, row[0], prio, assignee, title),
                )
            except sqlite3.IntegrityError:
                return f"duplicate task {code}"
            return None
        if cmd == "STATUS":
            if toks[2] not in VALID_STATUSES:
                return f"invalid status {toks[2]}"
            cur = self.conn.execute("UPDATE tasks SET status = ? WHERE code = ?", (toks[2], toks[1]))
            return f"unknown task {toks[1]}" if cur.rowcount == 0 else None
        if cmd == "DELETE":
            cur = self.conn.execute("DELETE FROM tasks WHERE code = ?", (toks[1],))
            return f"unknown task {toks[1]}" if cur.rowcount == 0 else None
        return f"invalid batch command {cmd}"

    def list_project(self, line_no: int, proj: str) -> list[str]:
        row = self.conn.execute("SELECT id FROM projects WHERE name = ?", (proj,)).fetchone()
        if row is None:
            return [f"ERROR line {line_no}: unknown project {proj}"]
        rows = self.conn.execute(
            "SELECT code, priority, status, assignee, title FROM tasks "
            "WHERE project_id = ? ORDER BY priority ASC, code ASC",
            (row[0],),
        ).fetchall()
        if not rows:
            return [f"LIST {proj}: NONE"]
        return [f"LIST {proj}:"] + [
            f"  {c} [P{p}] ({s}) {a}: {t}" for c, p, s, a, t in rows
        ]

    def list_assignee(self, name: str) -> list[str]:
        rows = self.conn.execute(
            "SELECT t.code, p.name, t.priority, t.status, t.title FROM tasks t "
            "JOIN projects p ON p.id = t.project_id "
            "WHERE t.assignee = ? AND t.status != 'done' ORDER BY t.priority ASC, t.code ASC",
            (name,),
        ).fetchall()
        if not rows:
            return [f"ASSIGNEE {name}: NONE"]
        return [f"ASSIGNEE {name}:"] + [
            f"  {c} ({proj}) [P{p}] ({s}): {t}" for c, proj, p, s, t in rows
        ]

    def summary(self) -> list[str]:
        rows = self.conn.execute(
            "SELECT p.name, "
            "SUM(CASE WHEN t.status = 'open' THEN 1 ELSE 0 END), "
            "SUM(CASE WHEN t.status = 'in_progress' THEN 1 ELSE 0 END), "
            "SUM(CASE WHEN t.status = 'done' THEN 1 ELSE 0 END), "
            "COUNT(t.code) "
            "FROM projects p LEFT JOIN tasks t ON t.project_id = p.id "
            "GROUP BY p.id, p.name ORDER BY p.name ASC"
        ).fetchall()
        if not rows:
            return ["SUMMARY: NONE"]
        return ["SUMMARY:"] + [
            f"  {p}: open={o} in_progress={ip} done={d} total={tot}"
            for p, o, ip, d, tot in rows
        ]


def main() -> None:
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    tracker = Tracker()
    in_batch, batch_failed, batch_count = False, False, 0

    for line_no, raw in enumerate(sys.stdin.read().splitlines(), start=1):
        stripped = raw.strip()
        if not stripped or stripped.startswith("#"):
            continue
        toks = stripped.split()
        cmd = toks[0]
        if in_batch:
            if cmd == "END":
                if not batch_failed:
                    tracker.conn.execute("COMMIT")
                    print(f"BATCH COMMITTED {batch_count}")
                in_batch, batch_failed, batch_count = False, False, 0
            elif not batch_failed:
                err = tracker.mutate(toks)
                if err:
                    tracker.conn.execute("ROLLBACK")
                    print(f"BATCH ROLLBACK line {line_no}: {err}")
                    batch_failed = True
                else:
                    batch_count += 1
            continue
        if cmd == "BATCH":
            tracker.conn.execute("BEGIN")
            in_batch, batch_failed, batch_count = True, False, 0
        elif cmd == "LIST":
            print("\n".join(tracker.list_project(line_no, toks[1])))
        elif cmd == "ASSIGNEE":
            print("\n".join(tracker.list_assignee(toks[1])))
        elif cmd == "SUMMARY":
            print("\n".join(tracker.summary()))
        else:
            err = tracker.mutate(toks)
            if err:
                print(f"ERROR line {line_no}: {err}")


if __name__ == "__main__":
    main()
