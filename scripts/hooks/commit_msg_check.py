#!/usr/bin/env python3
"""Checks a commit message against the staged change (run by `commit-msg`).

1. The message is in English (AGENTS.md writing rule 6).
2. A change to a rule carries its record (AGENTS.md, "Changing the rules"): when a staged
   file states or enforces a rule, the message names an ADR and an ADR is staged too.
3. A change to the design does as well (PLANNING.md §2): when ARCHITECTURE.md is staged,
   the message names an ADR and an ADR is staged (ADR-0004, the third retrospective).
4. A unit's change says how it stands to its plan (PLANNING.md §1): when a file under
   `crates/` or `spikes/`, or ROADMAP.md, is staged, the message holds a line
   `Plan: as approved`, or `Plan: changed — <what>, approved <YYYY-MM-DD>` (ADR-0023, the
   tenth retrospective). Whether the human approved, nothing checks.
5. A unit counts itself (PLANNING.md §7): when the staged ROADMAP.md rewrites §1's
   `**Done**` entry, which each unit overwrites at its end, it changes the count of units
   since the last retrospective too (ADR-0004, M2's retrospective). Whether the count is
   raised by one, nothing checks.
6. A unit's end is written (PLANNING.md §1): when a file under `crates/` or `spikes/`,
   ROADMAP.md or Cargo.lock is staged, and no rule file, the staged ROADMAP.md rewrites the
   Done entry, unless the message holds a line `Unit: continues — <what is left>`, for a
   commit that ends no unit. Two raises of brodo ended without it (ADR-0004, the
   retrospective after M4's close). Whether a commit so marked does end no unit, nothing
   checks.
"""

import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "audit"))
from common import JAPANESE  # noqa: E402
ADR_NAME = re.compile(r"\bADR-\d{4}\b")
RULE_FILES = re.compile(
    r"^(AGENTS|PLANNING|CODING|TESTING|AUDITING)\.md$"
    r"|^(clippy|rustfmt|rust-toolchain|deny)\.toml$|^\.betterleaks\.toml$"
    r"|^scripts/(audit|hooks)/|^\.claude/settings\.json$|^\.cargo/config\.toml$"
)
# The design, which changes through an ADR first (PLANNING.md §2).
DESIGN_FILES = re.compile(r"^ARCHITECTURE\.md$")
# The files a unit's plan holds, and the line that says how the commit stands to it.
PLAN_FILES = re.compile(r"^(crates/|spikes/|ROADMAP\.md$)")
PLAN_LINE = re.compile(r"^Plan: (as approved|changed — .+, approved \d{4}-\d{2}-\d{2})$", re.MULTILINE)
# A unit's end, and the count it must change with it (PLANNING.md §7).
DONE_LINE = re.compile(r"^[+-]- \*\*Done\*\*:", re.MULTILINE)
UNITS_LINE = re.compile(r"^[+-]- \*\*Units since the last retrospective\*\*:", re.MULTILINE)
# A unit's change, which ends by rewriting the Done entry unless the message says it does not.
UNIT_FILES = re.compile(r"^(crates/|spikes/|ROADMAP\.md$|Cargo\.lock$)")
CONTINUES_LINE = re.compile(r"^Unit: continues — .+$", re.MULTILINE)
# A lint level in Cargo.toml is a rule too.
LINT_LEVEL = re.compile(r'^[+-]\s*[\w:]+\s*=\s*"(allow|warn|deny|forbid)"', re.MULTILINE)


def git(*args: str) -> str:
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def main() -> int:
    with open(sys.argv[1], encoding="utf-8") as handle:
        message = "\n".join(l for l in handle.read().split("\n") if not l.startswith("#"))
    if JAPANESE.search(message):
        print("commit-msg: the message must be in English (AGENTS.md writing rule 6).", file=sys.stderr)
        return 1
    staged = git("diff", "--cached", "--name-only").split()
    if any(PLAN_FILES.search(f) for f in staged) and not PLAN_LINE.search(message):
        print(
            "commit-msg: this changes crates/, spikes/ or ROADMAP.md, so the message must hold a "
            "line 'Plan: as approved' or 'Plan: changed — <what>, approved <YYYY-MM-DD>' "
            "(PLANNING.md §1).",
            file=sys.stderr,
        )
        return 1
    if "ROADMAP.md" in staged:
        roadmap = git("diff", "--cached", "-U0", "--", "ROADMAP.md")
        if DONE_LINE.search(roadmap) and not UNITS_LINE.search(roadmap):
            print(
                "commit-msg: this rewrites ROADMAP.md's Done entry, a unit's end, so it must "
                "change the count of units since the last retrospective too (PLANNING.md §7).",
                file=sys.stderr,
            )
            return 1
    rules = [f for f in staged if RULE_FILES.search(f)]
    done = DONE_LINE.search(git("diff", "--cached", "-U0", "--", "ROADMAP.md"))
    unit = any(UNIT_FILES.search(f) for f in staged) and not rules
    if unit and not done and not CONTINUES_LINE.search(message):
        print(
            "commit-msg: this changes crates/, spikes/, ROADMAP.md or Cargo.lock, so it ends a "
            "unit and must rewrite ROADMAP.md's Done entry, or hold a line 'Unit: continues — "
            "<what is left>' (PLANNING.md §1).",
            file=sys.stderr,
        )
        return 1
    if LINT_LEVEL.search(git("diff", "--cached", "-U0", "--", "Cargo.toml")):
        rules.append("Cargo.toml (a lint level)")
    design = [f for f in staged if DESIGN_FILES.search(f)]
    if not rules and not design:
        return 0
    adr_staged = any(f.startswith("docs/adr/0") for f in staged)
    if not ADR_NAME.search(message) or not adr_staged:
        what = "a rule (" + ", ".join(rules) + ")" if rules else "the design (ARCHITECTURE.md)"
        print(
            "commit-msg: this changes " + what + ", so the message must name an ADR and an "
            "ADR must be staged (AGENTS.md, \"Changing the rules\"; PLANNING.md §2).",
            file=sys.stderr,
        )
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
