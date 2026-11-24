#!/usr/bin/env python3
"""No relative path may lead outside the project (CODING.md Rule 14).

An absolute path into a home or temporary directory is betterleaks' to find, by the
`path-outside-project` rule in `.betterleaks.toml`, because the commit hooks run betterleaks
and not this. What a pattern cannot judge is a relative path: `../x` is fine in one file and
names a sibling of the project in another. This resolves each `../` path against the file
that holds it and fails when the result is outside the root.

betterleaks does not read binary files, so a PNG (a golden image, TESTING.md T7) is checked
here too: it may carry no text chunk (`tEXt`, `zTXt`, `iTXt`), where an encoder can write a
path, a user name or a date.

A script lives in `scripts/` (CODING.md L4, ADR-0039 D6): no file git tracks elsewhere is
a Python or shell script by its suffix, or executable by its mode.
"""

import os
import re
import struct
import subprocess
import sys
from pathlib import Path

from common import EXTRA_FILES, ROOT, TEXT, walk

RELATIVE = re.compile(r"(?<![\w.])((?:\.\./)+[^\s)\]'\"`>]*)")


def files() -> list[Path]:
    return list(walk(ROOT, lambda n: Path(n).suffix in TEXT or n in EXTRA_FILES))


PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
TEXT_CHUNKS = {b"tEXt", b"zTXt", b"iTXt"}


def png_text(path: Path, root: Path = ROOT) -> list[str]:
    data = path.read_bytes()
    if not data.startswith(PNG_SIGNATURE):
        return [f"  {path.relative_to(root)}: not a PNG"]
    out, at = [], len(PNG_SIGNATURE)
    while at + 8 <= len(data):
        (length,), kind = struct.unpack(">I", data[at:at + 4]), data[at + 4:at + 8]
        if kind in TEXT_CHUNKS:
            out.append(f"  {path.relative_to(root)}: a {kind.decode()} chunk; write the image without text")
        at += 12 + length
    return out


def pngs() -> list[Path]:
    return list(walk(ROOT, lambda n: n.lower().endswith(".png")))


def outside(paths: list[Path], root: Path = ROOT) -> list[str]:
    """`file:line` for each relative path that, resolved against its file, leaves `root`."""
    out = []
    for path in paths:
        for number, line in enumerate(path.read_text(errors="replace").split("\n"), 1):
            for match in RELATIVE.finditer(line):
                target = Path(os.path.normpath(path.parent / match.group(1)))
                if not target.is_relative_to(root):
                    out.append(
                        f"  {path.relative_to(root)}:{number}: {match.group(1)} leads outside the project"
                    )
    return out


SCRIPT_SUFFIXES = (".py", ".sh", ".bash")


SPIKE_RUN = re.compile(r"^spikes/[^/]+/run\.sh$")


def scripts_outside(root: Path = ROOT) -> list[str]:
    """Each file git tracks outside `scripts/` that is a script (L4), but a spike's
    `spikes/<name>/run.sh` that is not executable (TESTING.md T13)."""
    listed = subprocess.run(["git", "ls-files", "-s"], cwd=root, capture_output=True, text=True)
    out = []
    for line in listed.stdout.splitlines():
        mode, path = line.split(" ", 1)[0], line.split("\t", 1)[-1]
        if path.startswith("scripts/") or (SPIKE_RUN.match(path) and mode != "100755"):
            continue
        if path.endswith(SCRIPT_SUFFIXES) or mode == "100755":
            out.append(f"  {path}: a script outside scripts/ (CODING.md L4)")
    return out


def main() -> int:
    failures = [f for png in pngs() for f in png_text(png)] + outside(files()) + scripts_outside()
    if failures:
        print("\n".join(failures))
        return 1
    print("  PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
