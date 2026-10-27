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
"""

import re
import subprocess
import sys

JAPANESE = re.compile("[\u3040-\u30ff\u3400-\u4dbf\u4e00-\u9fff\uff66-\uff9f]")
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
    rules = [f for f in staged if RULE_FILES.search(f)]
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
