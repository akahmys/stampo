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
   retrospective after M4's close). A commit that changes `crates/` and ticks a box of
   ROADMAP.md ends one whatever it says: the lattice node's (5e270ea) had said it
   continued (ADR-0040, M6's retrospective). Whether any other so marked ends none,
   nothing checks.
7. A test added is shown to fail (TESTING.md T3): when the staged change under `crates/`
   adds more `#[test]` lines than it removes, the message holds `break_once.py`'s last
   line, `N of N breaks as expected`; `Breaks: none — <why>` does not pass there (ADR-0039
   D6). Five tests of a face's slope had landed with `Breaks: none — functions added, none
   changed`, and one of seven breaks run after found no test failing (the retrospective of
   2026-12-17). Whether the line was copied from a run, nothing checks.
8. A test removed carries its record (TESTING.md T2): when a staged `test-list.txt` loses a
   test's name, one no line it gains keeps, the message names an ADR and an ADR is staged
   (ADR-0041): a test deleted, renamed, swapped for another or left out by `cfg`, and a
   doctest removed, the lists being held to the tests by `tests.py`. A test moved to
   another file keeps its name. A count of `#[test]` lines had let a rename, a swap, a
   `cfg` and a doctest through (the retrospective of 2026-11-21). A test `#[ignore]`d is
   T1's, checked by the audit.
9. Commits kept apart (PLANNING.md §1): a change to a rule stages nothing under
   `crates/*/src/`, the rule's own tests allowed (ADR-0039 D6). A golden file goes with the
   code that changes it, so that each commit passes its tests alone: a graph's golden
   files kept apart had left its code's commit failing three tests (the second
   retrospective of 2026-11-22).
10. A pass quoted is the commit's (PLANNING.md §1): a message holding
   `=== AUDIT PASSED ===` is refused unless the gate's record, `out/gate-passed` written by
   `scripts/audit/passed.py`, is the staged tree's hash (ADR-0021 G6). A commit had
   carried the line from a gate run on a prototype's tree (`7bb6dee`, the retrospective of
   2026-12-18). Whether a message without the line should hold it, nothing checks.
11. A unit's end says what it redid (PLANNING.md §1): when the staged ROADMAP.md raises the
   count of units, the message holds a line `Redone: <what>` or `Redone: none`, and `none`
   is refused while `scripts/audit/redone.py`'s record holds a gate or breaks failed since
   the last unit's end. Three units in a row had said `none` wrongly (ADR-0040, the
   retrospective of 2026-12-27). What the line says of a step neither ran, nothing checks.
12. A unit's end says what a measurement corrected (PLANNING.md §1): the same message holds a
   line `Corrected: <what>` or `Corrected: none`. ROADMAP.md's list of them had stayed empty
   over five units (ADR-0040, the retrospective of 2026-12-29). Its truth, nothing checks.
"""

import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "audit"))
from common import JAPANESE  # noqa: E402
import redone  # noqa: E402
from retrospective import UNITS  # noqa: E402

ADR_NAME = re.compile(r"\bADR-\d{4}\b")
RULE_FILES = re.compile(
    r"^(AGENTS|PLANNING|CODING|TESTING|AUDITING)\.md$"
    r"|^(clippy|rustfmt|rust-toolchain|deny)\.toml$|^\.betterleaks\.toml$"
    r"|^scripts/(audit|hooks)/|^\.claude/settings\.json$|^\.agents/hooks\.json$|^\.cargo/config\.toml$"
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
# A box of a milestone's checklist ticked.
TICKED = re.compile(r"^\+\s*- \[x\]", re.MULTILINE)
# A lint level in Cargo.toml is a rule too.
LINT_LEVEL = re.compile(r'^[+-]\s*[\w:]+\s*=\s*"(allow|warn|deny|forbid)"', re.MULTILINE)
# A test added or removed, and the lines that say how a test added was broken (T3).
TEST_ADDED = re.compile(r"^\+\s*#\[test\]", re.MULTILINE)
# A test list's line, `<kind> <target> <test>`, its test's name the rest after the target.
LISTED = re.compile(r"^([+-])(?![+-])\S+ \S+ (.+)$", re.MULTILINE)
# What a unit's end says it redid.
REDONE_LINE = re.compile(r"^Redone: (\S.*)$", re.MULTILINE)
# What a unit's end says a measurement corrected.
CORRECTED_LINE = re.compile(r"^Corrected: \S", re.MULTILINE)
BREAK_LINE = re.compile(r"^(\d+) of \1 breaks as expected$", re.MULTILINE)
# What a rule's commit keeps apart from (PLANNING.md §1).
SOURCE = re.compile(r"^crates/[^/]+/src/")
# A gate's pass quoted, and the record of the tree it passed on (ADR-0021 G6).
PASSED_LINE = re.compile(r"^=== AUDIT PASSED ===$", re.MULTILINE)
RECORD = Path("out") / "gate-passed"


def git(*args: str) -> str:
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def main() -> int:
    with open(sys.argv[1], encoding="utf-8") as handle:
        message = "\n".join(l for l in handle.read().split("\n") if not l.startswith("#"))
    if JAPANESE.search(message):
        print("commit-msg: the message must be in English (AGENTS.md writing rule 6).", file=sys.stderr)
        return 1
    if PASSED_LINE.search(message) and not passed_here():
        print(
            "commit-msg: the message quotes '=== AUDIT PASSED ===', but the gate's last pass "
            f"({RECORD}) was not on the tree staged; run the gate on it (PLANNING.md §1, "
            "ADR-0021 G6).",
            file=sys.stderr,
        )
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
        said = REDONE_LINE.search(message)
        if raised() and not said:
            print(
                "commit-msg: this raises the count of units, so the message must hold a line "
                "'Redone: <what was run again, and why>' or 'Redone: none' (PLANNING.md §1).",
                file=sys.stderr,
            )
            return 1
        if raised() and not CORRECTED_LINE.search(message):
            print(
                "commit-msg: this raises the count of units, so the message must hold a line "
                "'Corrected: <each claim a measurement corrected, each check found passing "
                "without checking>' or 'Corrected: none' (PLANNING.md §1).",
                file=sys.stderr,
            )
            return 1
        kept = redone.since(Path(git("rev-parse", "--show-toplevel").strip()))
        if raised() and said[1] == "none" and kept:
            print(
                "commit-msg: the message says 'Redone: none', but since the last unit's end "
                f"{redone.RECORD} holds: " + "; ".join(kept) + " (PLANNING.md §1).",
                file=sys.stderr,
            )
            return 1
    rules = [f for f in staged if RULE_FILES.search(f)]
    roadmap = git("diff", "--cached", "-U0", "--", "ROADMAP.md")
    done = DONE_LINE.search(roadmap)
    if any(f.startswith("crates/") for f in staged) and TICKED.search(roadmap) and not done:
        print(
            "commit-msg: this changes crates/ and ticks a box of ROADMAP.md, so it ends a unit "
            "and must rewrite the Done entry, whatever its 'Unit:' line says (PLANNING.md §1).",
            file=sys.stderr,
        )
        return 1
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
    apart = kept_apart(staged, rules)
    if apart:
        print(apart, file=sys.stderr)
        return 1
    code = git("diff", "--cached", "-U0", "--", "crates/")
    added = len(TEST_ADDED.findall(code))
    removed = len(re.findall(r"^-\s*#\[test\]", code, re.MULTILINE))
    lists = [f for f in staged if f.endswith("test-list.txt")]
    changed = LISTED.findall(git("diff", "--cached", "-U0", "--", *lists)) if lists else []
    lost = {n for s, n in changed if s == "-"} - {n for s, n in changed if s == "+"}
    if added > removed and not BREAK_LINE.search(message):
        print(
            "commit-msg: this adds a test, so the message must hold break_once.py's last line, "
            "'N of N breaks as expected' (TESTING.md T3).",
            file=sys.stderr,
        )
        return 1
    design = ["the design (ARCHITECTURE.md)" for f in staged if DESIGN_FILES.search(f)]
    if lost:
        design.append("a test removed (TESTING.md T2): " + ", ".join(sorted(lost)[:5]))
    if not rules and not design:
        return 0
    adr_staged = any(f.startswith("docs/adr/0") for f in staged)
    if not ADR_NAME.search(message) or not adr_staged:
        what = "a rule (" + ", ".join(rules) + ")" if rules else ", ".join(design)
        print(
            "commit-msg: this changes " + what + ", so the message must name an ADR and an "
            "ADR must be staged (AGENTS.md, \"Changing the rules\"; PLANNING.md §2).",
            file=sys.stderr,
        )
        return 1
    return 0


def raised() -> bool:
    """Whether the staged ROADMAP.md raises the count of units."""
    counts = [UNITS.search(git("show", t)) for t in ("HEAD:ROADMAP.md", ":ROADMAP.md")]
    return all(counts) and int(counts[1][1]) > int(counts[0][1])


def passed_here() -> bool:
    """Whether the gate's record names the staged tree."""
    record = Path(git("rev-parse", "--show-toplevel").strip()) / RECORD
    return record.exists() and record.read_text().strip() == git("write-tree").strip()


def kept_apart(staged: list, rules: list) -> str:
    """Why the staged files should be two commits (PLANNING.md §1), or an empty string."""
    source = [f for f in staged if SOURCE.search(f)]
    if rules and source:
        return ("commit-msg: this changes a rule (" + ", ".join(rules) + ") and code ("
                + ", ".join(source[:3]) + "); a change of rule goes in a commit of its own "
                "(PLANNING.md §1).")
    return ""


if __name__ == "__main__":
    sys.exit(main())
