"""Run on Linux with python3 scripts/test_activate.py. No systemd host required."""
import sqlite3
import tempfile
import unittest
from pathlib import Path
from unittest.mock import call, patch

import activate


@patch("activate.systemctl")
@patch("activate.wait_healthy")
class UpgradeTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.stage = self.root / "upload"
        self.db = self.root / "site.db"
        self.backups = self.root / "backups"
        self.old = self.root / "colophon"
        self.index = self.root / "src/admin/dist/index.html"
        self.index.parent.mkdir(parents=True)
        self.index.write_text("old")
        self.old.write_text("previous")
        (self.stage / "dist").mkdir(parents=True)
        (self.stage / "colophon").write_text("#!/bin/sh\nexit 0\n")
        (self.stage / "dist/index.html").write_text("new")
        conn = sqlite3.connect(self.db)
        self.addCleanup(conn.close)
        conn.execute("PRAGMA journal_mode=WAL")
        conn.execute("CREATE TABLE posts(title TEXT)")
        conn.execute("INSERT INTO posts VALUES ('published')")
        conn.commit()

    def upgrade(self):
        activate.activate(self.stage, self.root, self.db, self.backups,
                          "http://localhost:2000/api/v1/health", "demo")

    def test_ok(self, health, system):
        self.upgrade()
        self.assertEqual(self.index.read_text(), "new")
        self.assertTrue(self.old.read_text().startswith("#!"))
        snapshot, = self.backups.glob("*.db")
        with sqlite3.connect(snapshot) as backup:
            self.assertEqual(backup.execute("SELECT * FROM posts").fetchone(), ("published",))
        system.assert_has_calls([call("stop", "demo"), call("start", "demo")])

    def test_failed_health_rolls_back_both(self, health, system):
        health.side_effect = [None, RuntimeError("bad upgrade"), None]
        with self.assertRaisesRegex(RuntimeError, "bad upgrade"):
            self.upgrade()
        self.assertEqual(self.old.read_text(), "previous")
        self.assertEqual(self.index.read_text(), "old")
        self.assertEqual(health.call_count, 3)
        self.assertEqual(system.call_args, call("start", "demo"))

    def test_backup_failure_keeps_old_files(self, health, system):
        self.backups.touch()
        with self.assertRaises(FileExistsError):
            self.upgrade()
        self.assertEqual(self.old.read_text(), "previous")
        self.assertEqual(self.index.read_text(), "old")
        self.assertEqual(system.call_args, call("start", "demo"))


if __name__ == "__main__":
    unittest.main()
