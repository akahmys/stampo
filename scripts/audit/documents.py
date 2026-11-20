#!/usr/bin/env python3
"""The writing rules in AGENTS.md that a script can check.

1. Language: no Japanese script in the repository's text files (AGENTS.md writing rule 6).
2. Tense: `ARCHITECTURE.md` and `AGENTS.md` say what is true now. A line carrying both a
   date and a past-tense verb is the shape of a dated self-correction (writing rule 2).
3. Links: every relative Markdown link in the documents and in source comments resolves
   (writing rule 1).
4. The ADR index: no duplicate or missing number, the index and the directory agree in
   both directions, and every record carries a Status and a Date, its Status not `Accepted`
   once it holds an amendment.
5. No CLAUDE.md: Claude Code reads AGENTS.md only while none of these exists.
6. Sections: every `<DOCUMENT>.md §N` names a numbered section the document has, outside
   `docs/adr/` and `spikes/`, records of their day whose sections may since have moved
   (ADR-0039).
7. Scripts: every file in `scripts/audit/` and `scripts/hooks/` is named in AUDITING.md,
   which holds one line a step and is where a check is looked for (ADR-0039).
"""

import re
import sys
from pathlib import Path

from common import JAPANESE, ROOT, TEXT
from common import walk as walk_tree

PRESENT_TENSE = ["ARCHITECTURE.md", "AGENTS.md"]
DATE = re.compile(r"\b20\d\d-\d\d-\d\d\b")
PAST = re.compile(r"\b(was|were|had|used to|became|no longer|turned out)\b")
LINK = re.compile(r"\]\(([^)#:\s][^)\s#]*)(#[^)]*)?\)")
# The documents whose numbered sections are named, and a heading numbering one.
NUMBERED = ["AGENTS", "PLANNING", "CODING", "TESTING", "AUDITING", "ARCHITECTURE", "ROADMAP"]
REFERENCE = re.compile(r"\b(" + "|".join(NUMBERED) + r")(?:\.md)? §\s?(\d+(?:\.\d+)?)")
HEADING = re.compile(r"^#{2,3} (\d+(?:\.\d+)?)\.? ", re.MULTILINE)
RECORDS = ("docs/adr/", "spikes/")
SCRIPTS = ("scripts/audit", "scripts/hooks")


def walk() -> list[Path]:
    return list(walk_tree(ROOT, lambda n: Path(n).suffix in TEXT))


def language(paths: list[Path], root: Path = ROOT) -> list[str]:
    out = []
    for path in paths:
        for number, line in enumerate(path.read_text(errors="replace").split("\n"), 1):
            if JAPANESE.search(line):
                out.append(f"  {path.relative_to(root)}:{number}: Japanese text")
                break
    return out


def tense(root: Path = ROOT) -> list[str]:
    out = []
    for name in PRESENT_TENSE:
        fence = False
        for number, line in enumerate((root / name).read_text().split("\n"), 1):
            if line.strip().startswith("```"):
                fence = not fence
            elif not fence and DATE.search(line) and PAST.search(line):
                out.append(f"  {name}:{number}: dated past tense: {line.strip()[:80]}")
    return out


def links(paths: list[Path], root: Path = ROOT) -> list[str]:
    out = []
    for path in paths:
        if path.suffix not in {".md", ".rs"}:
            continue
        for match in LINK.finditer(path.read_text(errors="replace")):
            if ":" in match.group(1):
                continue
            if not (path.parent / match.group(1)).exists():
                out.append(f"  {path.relative_to(root)}: {match.group(1)} does not exist")
    return out


def adr_index(root: Path = ROOT) -> list[str]:
    out = []
    directory = root / "docs" / "adr"
    files = sorted(f for f in directory.glob("*.md") if f.name != "README.md")
    numbers = [int(f.name[:4]) for f in files]
    for number in sorted(set(numbers)):
        if numbers.count(number) > 1:
            out.append(f"  ADR-{number:04d} is used by more than one file")
    for number in range(1, max(numbers, default=0) + 1):
        if number not in numbers:
            out.append(f"  ADR-{number:04d} is missing; the numbering has a gap")
    readme = (directory / "README.md").read_text()
    indexed = set(re.findall(r"\]\((\d{4}-[a-z0-9-]+\.md)\)", readme))
    on_disk = {f.name for f in files}
    out += [f"  the index names {n}, which is not there" for n in sorted(indexed - on_disk)]
    out += [f"  {n} is not in the index" for n in sorted(on_disk - indexed)]
    for f in files:
        head = f.read_text().split("\n## ")[0]
        for field in ("**Status**", "**Date**"):
            if field not in head:
                out.append(f"  {f.name} has no {field}")
        if "\n## Amendment" in f.read_text() and "**Status**: Accepted" in head:
            out.append(f"  {f.name} has an amendment, and its Status is Accepted, not Amended")
    return out


def sections(paths: list[Path], root: Path = ROOT) -> list[str]:
    """`file:line` for each `<DOCUMENT>.md §N` naming a section its document lacks."""
    numbered = {}
    for name in NUMBERED:
        document = root / f"{name}.md"
        numbered[name] = set(HEADING.findall(document.read_text())) if document.exists() else set()
    out = []
    for path in paths:
        relative = path.relative_to(root).as_posix()
        if relative.startswith(RECORDS):
            continue
        for number, line in enumerate(path.read_text(errors="replace").split("\n"), 1):
            for name, section in REFERENCE.findall(line):
                if section not in numbered[name]:
                    out.append(f"  {relative}:{number}: {name}.md §{section} is no section of it")
    return out


def scripts(root: Path = ROOT) -> list[str]:
    """Each file of `SCRIPTS` whose name AUDITING.md does not hold."""
    auditing = root / "AUDITING.md"
    text = auditing.read_text() if auditing.exists() else ""
    out = []
    for folder in SCRIPTS:
        directory = root / folder
        files = sorted(directory.iterdir()) if directory.is_dir() else []
        for path in files:
            named = re.search(r"(?<![\w.-])" + re.escape(path.name) + r"(?![\w-])", text)
            if path.is_file() and not path.name.startswith(".") and not named:
                out.append(f"  {folder}/{path.name} is not named in AUDITING.md")
    return out


def instruction_files(root: Path = ROOT) -> list[str]:
    names = ["CLAUDE.md", ".claude/CLAUDE.md", "CLAUDE.local.md"]
    return [f"  {n} exists; Claude Code would stop reading AGENTS.md" for n in names
            if (root / n).exists()]


def main() -> int:
    paths = walk()
    failures = []
    checks = (
        ("language", lambda: language(paths)),
        ("tense", tense),
        ("links", lambda: links(paths)),
        ("ADR index", adr_index),
        ("instruction files", instruction_files),
        ("sections", lambda: sections(paths)),
        ("scripts", scripts),
    )
    for label, check in checks:
        found = check()
        if found:
            failures.append(f"  FAIL ({label}):")
            failures.extend(found)
    if failures:
        print("\n".join(failures))
        return 1
    print("  PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
