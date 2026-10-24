#!/usr/bin/env python3
"""Applies several replacements, writing nothing unless every one applies (ADR-0022).

A spec is a JSON list of replacements, each `{"file": "path from the root", "old": "exact
text", "new": "its replacement"}`, applied in order, to the text as the earlier ones left
it. Each `old` must occur exactly once in its file at its turn; if any does not, nothing is
written and the ones that failed are named. Otherwise every file changed is written once.

An edit that stops halfway, some files written and some not, is what this prevents.
"""

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: edit_all.py SPEC.json", file=sys.stderr)
        return 2
    spec = json.loads(Path(sys.argv[1]).read_text())
    texts: dict[str, str] = {}
    failures = []
    for n, edit in enumerate(spec):
        name = edit["file"]
        if name not in texts:
            texts[name] = (ROOT / name).read_text()
        count = texts[name].count(edit["old"])
        if count != 1:
            failures.append(f"#{n} in {name}: `old` occurs {count} times, not once")
            continue
        texts[name] = texts[name].replace(edit["old"], edit["new"])
    if failures:
        print("\n".join(f"  REFUSED {f}" for f in failures))
        print("nothing written")
        return 1
    for name, text in texts.items():
        (ROOT / name).write_text(text)
    print(f"{len(spec)} replacements in {len(texts)} files written")
    return 0


if __name__ == "__main__":
    sys.exit(main())
