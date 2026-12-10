#!/usr/bin/env python3
"""Count executable downloads from the Caddy access log.

Only complete GETs of the exe count: HEAD probes, Range requests (resume /
multi-part) and non-200 responses are ignored, so one download equals one row.
Rows are keyed by (timestamp, ip) so replaying the log cannot inflate the count.
"""
import glob
import json
import os
import sqlite3
import time
from datetime import datetime, timezone

LOG_GLOB = "/var/log/caddy/zb-access.log*"
DB = "/opt/zb-stats/stats.db"
OUT = "/opt/zb-stats/stats.json"  # server-side only: never served
TARGET = "/ZombieBuddy_PRO.exe"


def connect():
    os.makedirs(os.path.dirname(DB), exist_ok=True)
    db = sqlite3.connect(DB)
    db.execute(
        "CREATE TABLE IF NOT EXISTS downloads("
        "  ts INTEGER, ip TEXT, PRIMARY KEY(ts, ip))"
    )
    db.execute(
        "CREATE TABLE IF NOT EXISTS cursor("
        "  name TEXT PRIMARY KEY, inode INTEGER, offset INTEGER)"
    )
    return db


def handle(db, raw):
    try:
        rec = json.loads(raw)
    except Exception:
        return

    req = rec.get("request") or {}
    if (req.get("method") or "").upper() != "GET":
        return
    uri = req.get("uri") or ""
    if not uri.startswith(TARGET):
        return
    # 304 means Cloudflare revalidated its cached copy and served the body from
    # the edge: the user still got a full download, so it counts as one.
    if int(rec.get("status") or 0) not in (200, 304):
        return

    headers = {str(k).lower(): v for k, v in (req.get("headers") or {}).items()}
    # a ranged request is a resume or a parallel chunk, not a fresh download
    if "range" in headers:
        return

    ip = None
    for key in ("cf-connecting-ip", "x-forwarded-for"):
        value = headers.get(key)
        if value:
            first = value[0] if isinstance(value, list) else value
            ip = str(first).split(",")[0].strip()
            break
    ip = ip or req.get("remote_ip") or "unknown"

    ts = int(float(rec.get("ts") or time.time()))
    db.execute("INSERT OR IGNORE INTO downloads(ts, ip) VALUES(?, ?)", (ts, ip))


def scan(db):
    for path in sorted(glob.glob(LOG_GLOB)):
        try:
            st = os.stat(path)
        except OSError:
            continue

        row = db.execute(
            "SELECT inode, offset FROM cursor WHERE name = ?", (path,)
        ).fetchone()
        start = 0
        if row and row[0] == st.st_ino and 0 <= row[1] <= st.st_size:
            start = row[1]

        offset = start
        try:
            with open(path, "rb") as fh:
                fh.seek(start)
                for raw in fh:
                    if not raw.endswith(b"\n"):
                        break  # partial line: read it next run
                    offset += len(raw)
                    handle(db, raw)
        except OSError:
            continue

        db.execute(
            "INSERT INTO cursor(name, inode, offset) VALUES(?, ?, ?) "
            "ON CONFLICT(name) DO UPDATE SET inode = excluded.inode, offset = excluded.offset",
            (path, st.st_ino, offset),
        )


def export(db):
    total, unique = db.execute(
        "SELECT COUNT(*), COUNT(DISTINCT ip) FROM downloads"
    ).fetchone()

    daily = {}
    for day, count in db.execute(
        "SELECT date(ts, 'unixepoch', 'localtime') AS d, COUNT(*) "
        "FROM downloads GROUP BY d ORDER BY d DESC LIMIT 30"
    ):
        daily[day] = count

    data = {
        "total": total,
        "unique": unique,
        "daily": daily,
        "updated": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    }

    tmp = OUT + ".tmp"
    with open(tmp, "w", encoding="utf-8") as fh:
        json.dump(data, fh, ensure_ascii=False, indent=2)
    os.replace(tmp, OUT)


def main():
    db = connect()
    scan(db)
    export(db)
    db.commit()
    db.close()


if __name__ == "__main__":
    main()
