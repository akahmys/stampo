#!/usr/bin/env python3
"""The tree the gate passed on, kept so that a commit quoting its pass is held to it
(ADR-0021 G6).

    passed.py start   the record removed, and the tree the gate starts on noted
    passed.py end     the record written, if the tree is the one it started on

The tree is the working tree as `git add -A` would stage it: tracked and untracked files
not ignored, by a copy of the index, the index itself untouched; its hash is
`git write-tree`'s. `commit_msg_check.py` refuses a message holding `=== AUDIT PASSED ===`
unless the record is the staged tree's hash. A commit had carried the line from a gate run
on another tree, a prototype's (`7bb6dee`, the retrospective of 2026-12-18).

`end` runs only when every step passed, so a gate that fails leaves no record; it fails
when the tree changed while the gate ran, which then judged neither.
"""

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from common import ROOT

RECORD = Path("out") / "gate-passed"
STARTED = Path("out") / "gate-started"


def tree(root: Path) -> str:
    """The hash of `root`'s working tree as `git add -A` would stage it."""
    index = subprocess.run(["git", "rev-parse", "--git-path", "index"], cwd=root,
                           capture_output=True, text=True, check=True).stdout.strip()
    with tempfile.TemporaryDirectory() as tmp:
        copy = Path(tmp) / "index"
        if (root / index).exists():
            shutil.copy2(root / index, copy)
        env = {**os.environ, "GIT_INDEX_FILE": str(copy)}
        subprocess.run(["git", "add", "-A"], cwd=root, env=env, capture_output=True, check=True)
        return subprocess.run(["git", "write-tree"], cwd=root, env=env, capture_output=True,
                              text=True, check=True).stdout.strip()


def start(root: Path) -> None:
    (root / RECORD).unlink(missing_ok=True)
    (root / STARTED).parent.mkdir(parents=True, exist_ok=True)
    (root / STARTED).write_text(tree(root) + "\n")


def end(root: Path) -> str:
    """Why nothing was recorded, or an empty string once it was."""
    started = root / STARTED
    if not started.exists():
        return "no tree was noted at the gate's start"
    now = tree(root)
    if started.read_text().strip() != now:
        return "the tree changed while the gate ran; it judged neither"
    (root / RECORD).write_text(now + "\n")
    return ""


def main() -> int:
    if sys.argv[1:] == ["start"]:
        start(ROOT)
        return 0
    if sys.argv[1:] == ["end"]:
        why = end(ROOT)
        if why:
            print(f"  FAIL: {why}")
            return 1
        return 0
    print("usage: passed.py start | end")
    return 2


if __name__ == "__main__":
    sys.exit(main())
