#!/usr/bin/env python3
"""Checks on code that clippy has no lint for (CODING.md Rules 2, 8, 9, 15, 19 and 23).

    source.py            Rules 2, 15, 19 and 23, on production code
    source.py --errors   Rules 8 and 9, on every `src/` file whole

Production code is each `src/` file up to its `#[cfg(test)]` module, which clippy's
`items_after_test_module` keeps at the end of the file.

1. Rule 2: no `assert!`, `assert_eq!` or `assert_ne!`. `debug_assert!` is allowed.
2. Rule 15: no recursion. A cycle in a crate's call graph fails unless one function in it
   carries `// Bounded recursion: <the bound>` among the comments and attributes directly
   above its `fn`.

3. Rule 19: an `#[expect]` names only a lint CODING.md lets an exception cover, and the
   print lints only in an application crate (`project.py`). clippy holds the rest of Rule 19 (`expect`
   rather than `allow`, and a reason).
4. Rule 23: in the module `project.py`'s `SEALED` names for a crate, every file under
   `src/<module>/`, its production code read with its strings and comments blanked: no
   `crate::` path, a `use` tree's items each, whose first segment is not the module; no
   `super::` reaching past the module, counted from the file's depth below it; and no path
   from a crate the crate's manifest names, in any dependency kind, but those `SEALED`
   allows. The module's missing fails. A `super::` inside an inline module of production
   code is counted from its file's depth, and so may pass the module unseen.

5. Rule 8, with `--errors`: in a library crate's `src/`, no `Result` whose error is
   `String`, by any path, however its types nest or its lines break, and no `anyhow`.
6. Rule 9, with `--errors`: no `filter_map` or `flat_map` of `Result::ok`, by any path, or
   of a closure giving its argument's `.ok()`, however its lines break.

Rules 8 and 9 read each file with its strings, characters and comments blanked by a
lexer, `blank`, taken with `closing`, `arguments` and the patterns from brodo's
`scripts/audit/source.py` (MIT OR Apache-2.0, PROVENANCE.md): a grep line by line had
missed five of six cases with a known answer and found four of five that hold none
(the retrospective of 2026-11-21, `selftest.py`).

The call graph is built from names, so it is approximate. A call counts when it is a bare
`name(`, `self.name(` or `Self::name(`; `Vec::new()` inside `fn new` is not a call to
it. A function taking `self` and one that does not are two nodes, whatever their names: a
bare call reaches the second alone, `self.name(` the first alone, and `Self::name(` is
counted to both. Two functions of one name and one of those kinds in one crate are one node,
which can report a cycle that is not there; rename one. Recursion through a closure or a
trait object is not seen.
"""

import re
import sys
from pathlib import Path

from common import ROOT
from project import APPLICATIONS, SEALED, TOOLS

ASSERT = re.compile(r"(?<![\w:])(?:std::|core::)?assert(?:_eq|_ne)?!")
FN = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?fn\s+(\w+)")
RECEIVER = re.compile(r"\(\s*(?:&\s*(?:'\w+\s+)?)?(?:mut\s+)?self\s*[,):]")
MARKER = re.compile(r"^\s*// Bounded recursion: \S")
LINT_ATTRIBUTE = re.compile(r"#!?\[\s*(?:allow|expect)\s*\((.*?)\)\s*\]", re.DOTALL)
LINT_NAME = re.compile(r"^\s*([\w:]+)\s*$")
# The lints an exception may cover, by the rule that allows it.
EXEMPTABLE = {
    "clippy::too_many_lines",  # Rule 1
    "clippy::unwrap_used", "clippy::expect_used", "clippy::panic",  # Rule 2
    "clippy::unreachable", "clippy::todo", "clippy::unimplemented",  # Rule 2
    "clippy::wildcard_enum_match_arm", "clippy::match_wildcard_for_single_variants",  # Rule 7
    "clippy::too_many_arguments",  # Rule 10
    "clippy::cast_possible_truncation", "clippy::cast_possible_wrap",  # Rule 17
    "clippy::cast_sign_loss", "clippy::float_cmp",  # Rule 17
}
PRINTING = {"clippy::print_stdout", "clippy::print_stderr"}  # Rule 18
MAY_PRINT = set(APPLICATIONS) | set(TOOLS)
CALL = re.compile(r"(?:(?<![\w.:])|(?<=self\.)|(?<=Self::))(\w+)\s*\(")


def blank(text: str) -> str:
    """Text with each string's and character's contents and each comment made spaces, its
    quotes and line ends kept: its code alone, every character where it was. Read by a
    lexer, left to right, as rustc reads it: a line comment; a block comment, nested; a raw
    string, `r#"…"#`, `br…` or `cr…`; a string or byte string, over lines too; a character
    or byte, `'x'`, `'\\n'`, `'\\u{…}'`, told from a lifetime, `'a`, which is code."""
    out = list(text)
    n, i = len(text), 0

    def empty(start: int, end: int) -> None:
        for k in range(start, min(end, n)):
            if out[k] != "\n":
                out[k] = " "

    while i < n:
        c = text[i]
        two = text[i : i + 2]
        if two == "//":
            end = text.find("\n", i)
            end = n if end < 0 else end
            empty(i, end)
            i = end
        elif two == "/*":
            depth, k = 1, i + 2
            while k < n and depth:
                if text.startswith("/*", k):
                    depth, k = depth + 1, k + 2
                elif text.startswith("*/", k):
                    depth, k = depth - 1, k + 2
                else:
                    k += 1
            empty(i, k)
            i = k
        elif (raw := re.match(r'(?:b|c)?r(#*)"', text[i:])) and not ident_before(text, i):
            close = '"' + raw.group(1)
            start = i + raw.end()
            end = text.find(close, start)
            end = n if end < 0 else end
            empty(start, end)
            i = end + len(close)
        elif c == '"' or (two in ('b"', 'c"') and not ident_before(text, i)):
            k = i + (2 if c != '"' else 1)
            start = k
            while k < n and text[k] != '"':
                k += 2 if text[k] == "\\" else 1
            empty(start, k)
            i = k + 1
        elif c == "'" or (two == "b'" and not ident_before(text, i)):
            k = i + (2 if c != "'" else 1)
            char = re.match(r"\\(?:u\{[0-9A-Fa-f_]*\}|x[0-9A-Fa-f]{2}|.)'|[^\\']'", text[k:], re.DOTALL)
            if char:
                empty(k, k + char.end() - 1)
                i = k + char.end()
            else:
                i = k  # a lifetime or a label: code
        else:
            i += 1
    return "".join(out)


def ident_before(text: str, i: int) -> bool:
    """Whether the character before `i` continues an identifier, so that `b`, `c` or `r` at
    `i` ends a name rather than prefixing a literal."""
    return i > 0 and (text[i - 1].isalnum() or text[i - 1] == "_")


def line_of(text: str, at: int) -> int:
    return text.count("\n", 0, at) + 1


def closing(text: str, at: int, open_: str, close: str) -> int:
    """The index just past the bracket closing the one at `at`, or the text's end."""
    depth = 0
    for i in range(at, len(text)):
        if text[i] == open_:
            depth += 1
        elif text[i] == close and not arrow(text, i):
            depth -= 1
            if depth == 0:
                return i + 1
    return len(text)


def arrow(text: str, i: int) -> bool:
    """Whether the `>` at `i` ends `->` or `=>`, not a bracket."""
    return text[i] == ">" and i > 0 and text[i - 1] in "-="


def arguments(inside: str) -> list[str]:
    """Generic arguments split at their top-level commas."""
    out, depth, start = [], 0, 0
    for i, c in enumerate(inside):
        if c in "<([":
            depth += 1
        elif c in ">)]" and not arrow(inside, i):
            depth -= 1
        elif c == "," and depth == 0:
            out.append(inside[start:i])
            start = i + 1
    # A trailing comma, as `cargo fmt` writes one when the arguments break over lines.
    return out + [inside[start:]] if inside[start:].strip() else out


RESULT = re.compile(r"\bResult\s*<")
# An error with no type of its own (Rule 8): `String`, by any path, read with its white
# space removed.
STRING_TYPE = re.compile(r"^(?:(?:std|alloc)::string::)?String$")
ANYHOW = re.compile(r"\banyhow\b")
OK_PATH = re.compile(
    r"\b(?:filter_map|flat_map)\s*\(\s*(?:(?:std|core)\s*::\s*result\s*::\s*)?Result\s*"
    r"(?:::\s*<[^>]*>\s*)?::\s*ok\s*,?\s*\)"
)
OK_CLOSURE = re.compile(
    r"\b(?:filter_map|flat_map)\s*\(\s*(?:move\s*)?\|\s*(\w+)\s*(?::[^|]*)?\|\s*\1\s*\.\s*ok\s*\(\s*\)\s*,?\s*\)"
)


def errors(crate: Path, files: list[Path]) -> list[str]:
    """Rule 8 in a library crate, and Rule 9 in every crate, each file read whole, its
    strings and comments blanked."""
    out = []
    for path in files:
        text, where = blank(path.read_text()), path.relative_to(ROOT)
        if crate.name not in MAY_PRINT:
            for m in RESULT.finditer(text):
                end = closing(text, m.end() - 1, "<", ">")
                parts = arguments(text[m.end() : end - 1])
                if len(parts) == 2 and STRING_TYPE.match(re.sub(r"\s+", "", parts[1])):
                    out.append(f"  {where}:{line_of(text, m.start())}: an error with no type of its own (Rule 8)")
            out += [f"  {where}:{line_of(text, m.start())}: anyhow (Rule 8)" for m in ANYHOW.finditer(text)]
        for m in [*OK_PATH.finditer(text), *OK_CLOSURE.finditer(text)]:
            out.append(f"  {where}:{line_of(text, m.start())}: an error filtered away (Rule 9)")
    return out


def production(path: Path) -> list[str]:
    """The file's lines before its test module: a `#[cfg(test)]` at the start of a line,
    the next line not blank opening a `mod`. One on a field or a statement, indented, is
    production code's, and is read (CODING.md Rule 2)."""
    lines = path.read_text().split("\n")
    for i, line in enumerate(lines):
        if line != "#[cfg(test)]":
            continue
        following = next((n for n in lines[i + 1:] if n.strip()), "")
        if following.startswith(("mod ", "pub mod ", "pub(crate) mod ")):
            return lines[:i]
    return lines


def crates() -> list[Path]:
    roots = [p.parent for p in (ROOT / "crates").glob("*/src")]
    roots += [ROOT / tool for tool in TOOLS if (ROOT / tool / "src").is_dir()]
    return sorted(roots)


def asserts(files: list[Path]) -> list[str]:
    out = []
    for path in files:
        for number, line in enumerate(production(path), 1):
            code = line.split("//")[0]
            if ASSERT.search(code):
                out.append(f"  {path.relative_to(ROOT)}:{number}: assert in production code (Rule 2)")
    return out


def exceptions(crate: Path, files: list[Path]) -> list[str]:
    out = []
    allowed = EXEMPTABLE | (PRINTING if crate.name in MAY_PRINT else set())
    for path in files:
        text = "\n".join(production(path))
        for match in LINT_ATTRIBUTE.finditer(text):
            number = text.count("\n", 0, match.start()) + 1
            for part in match.group(1).split(","):
                if "reason" in part or not LINT_NAME.match(part):
                    continue
                lint = part.strip()
                if lint not in allowed:
                    out.append(f"  {path.relative_to(ROOT)}:{number}: {lint} may not be excepted (Rule 19)")
    return out


def called(code: str) -> set:
    """The functions a line calls, each by its name and whether it takes `self`."""
    out = set()
    for match in CALL.finditer(code):
        before = code[: match.start()]
        if not before.endswith("self."):
            out.add((match.group(1), False))
        if before.endswith(("self.", "Self::")):
            out.add((match.group(1), True))
    return out


def call_graph(files: list[Path]) -> tuple[dict, set, dict]:
    """Each function, by its name and whether it takes `self`, with those it calls; those
    whose recursion is marked bounded; and where each is."""
    calls, bounded, where = {}, set(), {}
    for path in files:
        current, marked = None, False
        lines = production(path)
        for number, line in enumerate(lines, 1):
            match = FN.match(line)
            stripped = line.strip()
            if match:
                signature = re.split(r"[{;]", "\n".join(lines[number - 1:]), maxsplit=1)[0]
                current = (match.group(1), bool(RECEIVER.search(signature)))
                calls.setdefault(current, set())
                where.setdefault(current, f"{path.relative_to(ROOT)}:{number}")
                if marked:
                    bounded.add(current)
                marked = False
                # A body begun on the signature's line: its calls count, the name's own not.
                _, brace, body = line.partition("{")
                if brace:
                    calls[current] |= called(body.split("//")[0])
                continue
            if stripped.startswith(("//", "#[")):
                marked = marked or bool(MARKER.match(line))
            elif stripped:
                marked = False
            if current:
                calls[current] |= called(line.split("//")[0])
    for name in calls:
        calls[name] &= calls.keys()
    return calls, bounded, where


def cycles(calls: dict) -> list[list[str]]:
    """Strongly connected components with a cycle, by Tarjan's algorithm, iteratively."""
    index, low, on_stack, stack, found, counter = {}, {}, set(), [], [], [0]
    for root in calls:
        if root in index:
            continue
        work = [(root, iter(sorted(calls[root])))]
        index[root] = low[root] = counter[0]
        counter[0] += 1
        stack.append(root)
        on_stack.add(root)
        while work:
            node, children = work[-1]
            child = next(children, None)
            if child is None:
                work.pop()
                if work:
                    low[work[-1][0]] = min(low[work[-1][0]], low[node])
                if low[node] == index[node]:
                    component = []
                    while True:
                        member = stack.pop()
                        on_stack.discard(member)
                        component.append(member)
                        if member == node:
                            break
                    if len(component) > 1 or node in calls[node]:
                        found.append(sorted(component))
            elif child not in index:
                index[child] = low[child] = counter[0]
                counter[0] += 1
                stack.append(child)
                on_stack.add(child)
                work.append((child, iter(sorted(calls[child]))))
            elif child in on_stack:
                low[node] = min(low[node], index[child])
    return found


def recursion(crate: Path) -> list[str]:
    calls, bounded, where = call_graph(sorted(crate.rglob("src/**/*.rs")))
    out = []
    for component in cycles(calls):
        if not bounded & set(component):
            names = ", ".join(f"{n[0]} ({where[n]})" for n in component)
            out.append(f"  recursion without a stated bound (Rule 15): {names}")
    return out


CRATE_PATH = re.compile(r"(?<![\w:$])crate\s*::\s*")
SUPERS = re.compile(r"(?<![\w:$])(?:super\s*::\s*)+")


DEPENDENCY_TABLE = re.compile(r"^\[(?:target\..+\.)?(?:dev-|build-)?dependencies(?:\.([\w-]+))?\]$")
DEPENDENCY_KEY = re.compile(r"^([\w-]+)\s*(?:\.|=)")


def manifest_crates(crate: Path) -> set:
    """The crates `crate`'s manifest names, in any dependency kind, as code names them. The
    system python may predate tomllib, so the manifest is read as text: a key of a
    dependency table, or a dependency's own table."""
    names, inside = set(), False
    for line in (crate / "Cargo.toml").read_text().split("\n"):
        stripped = line.split("#")[0].strip()
        if stripped.startswith("["):
            table = DEPENDENCY_TABLE.match(stripped)
            inside = bool(table) and table.group(1) is None
            if table and table.group(1):
                names.add(table.group(1))
        elif inside and (key := DEPENDENCY_KEY.match(stripped)):
            names.add(key.group(1))
    return {name.replace("-", "_") for name in names}


def heads(text: str, at: int) -> list:
    """The first segment of each path a `use` tree begun at `at` names: one, or, at a `{`,
    each of its top-level items'."""
    if text[at:at + 1] != "{":
        name = re.match(r"\w*", text[at:]).group(0)
        return [name]
    inside = text[at + 1 : closing(text, at, "{", "}") - 1]
    return [re.match(r"\s*(\w*)", part).group(1) for part in arguments(inside)]


def sealed(crate: Path, files: list[Path], settings: dict = None) -> list[str]:
    """Rule 23: the production code of the sealed module of `crate`, read with its strings
    and comments blanked, names no `crate::` path outside the module, no `super::` past it,
    and no crate of the manifest's but those allowed."""
    module, allowed = (SEALED if settings is None else settings).get(crate.name, (None, []))
    if module is None:
        return []
    base = crate / "src" / module
    if not base.is_dir():
        return [f"  {base.relative_to(ROOT)}: the sealed module is missing (Rule 23)"]
    banned = manifest_crates(crate) - set(allowed)
    out = []
    for path in files:
        if base not in path.parents:
            continue
        where = path.relative_to(ROOT)
        parts = path.relative_to(base).parts
        depth = len(parts) - (1 if parts[-1] == "mod.rs" else 0)
        text = blank("\n".join(production(path)))
        for m in CRATE_PATH.finditer(text):
            if any(head != module for head in heads(text, m.end())):
                out.append(f"  {where}:{line_of(text, m.start())}: `crate::` outside `{module}` (Rule 23)")
        for m in SUPERS.finditer(text):
            if m.group(0).count("super") > depth:
                out.append(f"  {where}:{line_of(text, m.start())}: `super::` past `{module}` (Rule 23)")
        for name in sorted(banned):
            for m in re.finditer(rf"(?<![\w:$]){name}\s*::", text):
                out.append(f"  {where}:{line_of(text, m.start())}: the crate `{name}` (Rule 23)")
    return out


def main() -> int:
    if sys.argv[1:] not in ([], ["--errors"]):
        print("usage: source.py [--errors]")
        return 2
    failures = []
    for crate in crates():
        files = sorted(crate.rglob("src/**/*.rs"))
        if sys.argv[1:] == ["--errors"]:
            failures += errors(crate, files)
            continue
        failures += asserts(files)
        failures += exceptions(crate, files)
        failures += recursion(crate)
        failures += sealed(crate, files)
    if failures:
        print("\n".join(failures))
        return 1
    print("  PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
