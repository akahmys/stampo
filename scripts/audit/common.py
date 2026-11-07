"""What the audit's scripts share: the tree they check and how its text files are found
(ADR-0034).

A script under `scripts/audit/` imports it by name, its own directory being on Python's path
when it runs; one elsewhere puts that directory there first. `ROOT` is the tree this file
sits in, so a copy's scripts check the copy.
"""

import os
import re
from collections.abc import Callable, Iterator
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent

# Directories never walked: git's, cargo's builds, and what the tests write.
SKIP_DIRS = {".git", "target", "out"}

# The text files checked, by suffix, and the hooks, which have none.
TEXT = {".md", ".rs", ".toml", ".py", ".sh", ".txt", ".json", ".yml", ".yaml"}
EXTRA_FILES = {"pre-commit", "commit-msg"}

# Hiragana, katakana, the CJK ideographs and half-width katakana (AGENTS.md writing rule 6).
JAPANESE = re.compile("[\u3040-\u30ff\u3400-\u4dbf\u4e00-\u9fff\uff66-\uff9f]")


def walk(root: Path, keep: Callable[[str], bool]) -> Iterator[Path]:
    """Each file under `root` whose name `keep` takes, `SKIP_DIRS` not entered, in
    `os.walk`'s order."""
    for directory, subdirs, names in os.walk(root):
        subdirs[:] = [d for d in subdirs if d not in SKIP_DIRS]
        for name in names:
            if keep(name):
                yield Path(directory) / name
