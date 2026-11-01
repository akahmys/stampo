#!/usr/bin/env python3
"""Applies several replacements, writing nothing unless every one applies (ADR-0022).

A spec is a list of replacements, applied in order, to the text as the earlier ones left
it. Each `old` must occur exactly once in its file at its turn; if any does not, nothing is
written and the ones that failed are named. Otherwise every file changed is written once.

    edit_all.py SPEC.json   a JSON list of {"file": "path from the root", "old": "exact
                            text", "new": "its replacement"}
    edit_all.py -           from standard input, a Python literal: a list of
                            ("path from the root", old, new) tuples, old and new in triple quotes, so that a
                            heredoc can hold text of many lines unescaped. It is read by
                            `ast.literal_eval`: no code in it runs.

An edit that stops halfway, some files written and some not, is what this prevents. Run
from a directory outside the tree it sits in, it refuses and writes nothing: the paths are
that tree's, so a copy's own script edits the copy (ADR-0022).
"""

import ast
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent


def parse_literal(text: str) -> list:
    """A spec from a Python literal of (file, old, new) tuples; ValueError on anything else."""
    value = ast.literal_eval(text)
    if not isinstance(value, list) or not all(
        isinstance(e, tuple) and len(e) == 3 and all(isinstance(s, str) for s in e) for e in value
    ):
        raise ValueError("not a list of (file, old, new) tuples of strings")
    return [{"file": f, "old": o, "new": n} for f, o, n in value]


def apply(spec: list, root: Path) -> list:
    """Applies `spec` under `root`: the failures, and nothing written if there are any."""
    texts: dict[str, str] = {}
    failures = []
    for n, edit in enumerate(spec):
        name = edit["file"]
        if name not in texts:
            texts[name] = (root / name).read_text()
        count = texts[name].count(edit["old"])
        if count != 1:
            failures.append(f"#{n} in {name}: `old` occurs {count} times, not once")
            continue
        texts[name] = texts[name].replace(edit["old"], edit["new"])
    if not failures:
        for name, text in texts.items():
            (root / name).write_text(text)
    return failures


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: edit_all.py SPEC.json | edit_all.py - (a Python literal on stdin)",
              file=sys.stderr)
        return 2
    if not Path.cwd().resolve().is_relative_to(ROOT):
        print(f"  REFUSED: run from {Path.cwd()}, outside {ROOT}, the tree this script writes "
              "into; run that tree's own edit_all.py\nnothing written")
        return 1
    try:
        if sys.argv[1] == "-":
            spec = parse_literal(sys.stdin.read())
        else:
            spec = json.loads(Path(sys.argv[1]).read_text())
    except (ValueError, SyntaxError) as e:
        print(f"  REFUSED the spec: {e}\nnothing written")
        return 1
    failures = apply(spec, ROOT)
    if failures:
        print("\n".join(f"  REFUSED {f}" for f in failures))
        print("nothing written")
        return 1
    print(f"{len(spec)} replacements in {len({e['file'] for e in spec})} files written")
    return 0


if __name__ == "__main__":
    sys.exit(main())
