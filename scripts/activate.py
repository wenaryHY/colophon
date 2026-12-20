"""Activate a staged Colophon upgrade on the systemd host."""
import base64
import fcntl
import json
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path


def snapshot(db, backups):
    backups.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=backups, prefix="predeploy-", suffix=".db", delete=False) as out:
        path = Path(out.name)
    try:
        with sqlite3.connect(db.as_uri() + "?mode=ro", uri=True) as src, sqlite3.connect(path) as dest:
            if not src.execute("SELECT 1 FROM sqlite_master WHERE type='table'").fetchone():
                raise ValueError("Empty source database")
            src.backup(dest)
            if dest.execute("PRAGMA integrity_check").fetchall() != [("ok",)]:
                raise ValueError("Database backup failed integrity check")
    except BaseException:
        path.unlink(missing_ok=True)
        raise
    print(f"Verified SQLite backup: {path}", flush=True)


def wait_healthy(url):
    client = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    for _ in range(20):
        try:
            with client.open(url, timeout=2) as response:
                data = json.load(response)
                if data.get("status") == "ok" and data.get("db") == "ok":
                    return
        except (OSError, ValueError):
            pass
        time.sleep(1)
    raise RuntimeError("Service or database did not become healthy")


def systemctl(action, service):
    subprocess.run(["systemctl", action, "--", service], check=True)


def activate(stage, root, db, backups, health, service):
    binary = root / "colophon"
    if not binary.is_file() or binary.is_symlink() or not db.is_file():
        raise ValueError("Expected an existing installation and SQLite database")
    if not (stage / "dist/index.html").is_file():
        raise ValueError("Incomplete admin UI")
    with (root / ".deploy.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        systemctl("is-active", service)
        wait_healthy(health)
        # Keep swaps on the same filesystem. The current binary and admin bundle
        # remain recoverable until the replacement has passed its health check.
        work = Path(tempfile.mkdtemp(prefix=".upgrade-", dir=root))
        new = work / "new"
        shutil.copyfile(stage / "colophon", new)
        new.chmod(0o755)
        subprocess.run([str(new), "--version"], check=True)
        changes = [(new, binary)]
        admin = root / "src/admin"
        if (admin / "dist").is_dir():
            shutil.copytree(stage / "dist", work / "bundle")
            changes.append((work / "bundle", admin / "dist"))
            if (admin / "admin.html").is_file():
                shutil.copyfile(stage / "dist/index.html", work / "index")
                (work / "index").chmod(0o644)
                changes.append((work / "index", admin / "admin.html"))
        switched = []
        try:
            systemctl("stop", service)
            snapshot(db, backups)
            for source, live in changes:
                previous = work / (source.name + ".old")
                live.rename(previous)
                switched.append((previous, live, source))
                source.rename(live)
            systemctl("start", service)
            wait_healthy(health)
        except BaseException:
            print(f"Upgrade failed. Rolling back files from {work}", file=sys.stderr)
            if switched:
                systemctl("stop", service)
            for previous, live, source in reversed(switched):
                if live.exists():
                    live.rename(source)
                previous.rename(live)
            systemctl("start", service)
            wait_healthy(health)
            shutil.rmtree(work)
            raise
        shutil.rmtree(work)
        print("Colophon upgrade passed its health check")


if __name__ == "__main__":
    root, db, backups, health, service, _ = base64.b64decode(sys.argv[2]).decode().split("\0")
    if not all(Path(p).is_absolute() for p in (root, db, backups)):
        raise ValueError("Deployment paths must be absolute")
    activate(Path(sys.argv[1]), Path(root), Path(db), Path(backups), health, service)
