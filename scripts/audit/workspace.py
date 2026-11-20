#!/usr/bin/env python3
"""Checks on the workspace manifests (CODING.md Rules 4, 11, 13, 19, 20 and L1; TESTING.md V1, V3, V4, T6).

1. Every member sits in `crates/` or is `xtask`, so `spikes/` never joins the build.
2. Every member declares `[lints] workspace = true`. Without it a crate escapes every lint
   in `[workspace.lints]`, `unsafe_code = "forbid"` included, and nothing else notices.
3. Dependencies point only down the layer order (Rule 11), in every dependency kind.
   A member missing from the order fails, so a new crate is placed before it is built.
   The order is in `project.py`.
4. Every member takes `version.workspace = true` (V1), and the workspace version is the
   last row of ROADMAP.md's release table, or 0.0.0 while the table is empty (V3).
5. Every dependency of a member is inherited from `[workspace.dependencies]` (Rule 20).
6. No cargo configuration in the repository sets `rustflags`, which can switch any lint
   off without a trace in the code (Rule 19). The audit also runs with `RUSTFLAGS` empty,
   which overrides a user-level configuration.
7. Every crate in `UNTRUSTED_INPUT` is fuzzed (T6): `fuzz/Cargo.toml` exists, is its own
   workspace, so cargo-fuzz never joins the main one, declares a target, and depends on
   the crate by path. Whether each way in has a target, and whether the targets run, is
   not checked.
8. Every dependency in `[workspace.dependencies]` is written inline, so that check 9 reads
   its version (Rule 20). That each comes from crates.io is `deny.toml`'s to check
   (Rule 13, ADR-0005).
9. No dependency in `[workspace.dependencies]` is asked by an exact version, `=`: a user's
   build could not resolve it beside another library asking the same crate by a range;
   `Cargo.lock` holds the versions (Rule 20, ADR-0005). `fuzz/` and `spikes/`, which no
   user builds, are not read.
10. `fuzz/Cargo.lock` and `fuzz/accepted/Cargo.lock` hold what their manifests resolve to,
   by `cargo metadata --locked --offline` on each: no build in the gate makes either, so a
   lock left without a crate the workspace has gained is otherwise found by no check (T6).
11. Each crate `fuzz/Cargo.lock` or `fuzz/accepted/Cargo.lock` shares with `Cargo.lock`
   is held at the versions `Cargo.lock` holds, so that the fuzzer runs the code the
   workspace builds: check 10 passes a lock holding an older version its manifest's range
   still takes, as brodo 1.0.0 was held there while the workspace raised it (T6).
12. With `--tags` alone, at the gate's version stage: each row of ROADMAP.md's release
   table has its tag, `v` + the version, on a commit whose `Cargo.toml` states that
   version (V4, ADR-0039 D6). The last row's tag may be missing while the working tree
   has changes not committed, since the version stage runs before the commit that sets a
   version, so a version's tag is checked at the next. Not at the push stage: a copy of
   the tree made by `git archive` carries no tags.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

from common import ROOT
from project import LAYERS, TOOLS, UNTRUSTED_INPUT

VERSION_INHERITED = re.compile(r"^version\.workspace\s*=\s*true\s*$", re.MULTILINE)
WORKSPACE_VERSION = re.compile(r'^version\s*=\s*"([^"]+)"', re.MULTILINE)
RELEASE_ROW = re.compile(r"^\|\s*(\d+\.\d+\.\d+)\s*\|", re.MULTILINE)
DEP_SECTION = re.compile(r"^\[(?:target\.[^\]]+\.)?(?:dev-|build-)?dependencies\]\s*$")
DEP_SUBTABLE = re.compile(r"^\[(?:target\.[^\]]+\.)?(?:dev-|build-)?dependencies\.([\w-]+)\]\s*$")
DEP_LINE = re.compile(r"^([\w-]+)(\.workspace)?\s*=\s*(.*)$")
LINTS = re.compile(r"^\[lints\]\s*\nworkspace\s*=\s*true\s*$", re.MULTILINE)


def metadata() -> dict:
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"],
        cwd=ROOT, capture_output=True, text=True, check=True,
    )
    return json.loads(out.stdout)


def check_package(pkg: dict, root: Path = ROOT) -> list[str]:
    out = []
    name = pkg["name"]
    manifest = Path(pkg["manifest_path"])
    rel = manifest.parent.relative_to(root)

    if not (rel.parts[0] == "crates" or name in TOOLS):
        out.append(f"  {name}: member at {rel} is outside crates/ (L1)")

    # The system python may predate tomllib, so the section is matched as text.
    text = manifest.read_text()
    if not LINTS.search(text) or re.search(r"^\[lints\.", text, re.MULTILINE):
        out.append(f"  {name}: does not declare `[lints] workspace = true` (Rule 4)")

    out += dependencies(name, text)
    if not VERSION_INHERITED.search(text):
        out.append(f"  {name}: does not declare `version.workspace = true` (V1)")

    if name in TOOLS:
        return out
    if name not in LAYERS:
        out.append(f"  {name}: not in the layer order in project.py (Rule 11)")
        return out
    rank = LAYERS.index(name)
    for dep in pkg["dependencies"]:
        target = dep["name"]
        kind = dep["kind"] or "normal"
        if target in TOOLS:
            out.append(f"  {name} -> {target} ({kind}): nothing depends on tooling (Rule 11)")
        elif target in LAYERS and LAYERS.index(target) >= rank:
            out.append(f"  {name} -> {target} ({kind}): points up the layer order (Rule 11)")
    return out


def dependencies(name: str, text: str) -> list[str]:
    out, in_section, subtable = [], False, None
    for line in text.split("\n"):
        stripped = line.split("#")[0].strip()
        if stripped.startswith("["):
            in_section = bool(DEP_SECTION.match(stripped))
            match = DEP_SUBTABLE.match(stripped)
            if subtable:
                out.append(f"  {name}: dependency {subtable} is not inherited from the workspace (Rule 20)")
            subtable = match.group(1) if match else None
            continue
        if subtable and re.match(r"^workspace\s*=\s*true$", stripped):
            subtable = None
        elif in_section and stripped:
            match = DEP_LINE.match(stripped)
            inherited = match and (match.group(2) or re.search(r"\bworkspace\s*=\s*true\b", match.group(3)))
            if not inherited:
                dep = match.group(1) if match else stripped
                out.append(f"  {name}: dependency {dep} is not inherited from the workspace (Rule 20)")
    if subtable:
        out.append(f"  {name}: dependency {subtable} is not inherited from the workspace (Rule 20)")
    return out


def cargo_config(root: Path = ROOT) -> list[str]:
    out = []
    for path in [root / ".cargo" / "config", root / ".cargo" / "config.toml"]:
        if path.is_file() and "rustflags" in path.read_text():
            out.append(f"  {path.relative_to(root)} sets rustflags (Rule 19)")
    return out


def release_table(root: Path = ROOT) -> list[str]:
    stated = WORKSPACE_VERSION.search((root / "Cargo.toml").read_text())
    roadmap = (root / "ROADMAP.md").read_text()
    section = roadmap.split("## 5. Releases", 1)[-1].split("\n## ", 1)[0]
    rows = RELEASE_ROW.findall(section)
    expected = rows[-1] if rows else "0.0.0"
    if not stated or stated.group(1) != expected:
        found = stated.group(1) if stated else "none"
        return [f"  Cargo.toml version {found}, ROADMAP.md's release table says {expected} (V3)"]
    return []


def tags(root: Path = ROOT) -> list[str]:
    """Each release row whose tag is missing or on a commit stating another version (V4)."""
    git = lambda *args: subprocess.run(["git", *args], cwd=root, capture_output=True, text=True)
    section = (root / "ROADMAP.md").read_text().split("## 5. Releases", 1)[-1].split("\n## ", 1)[0]
    rows = RELEASE_ROW.findall(section)
    pending = bool(git("status", "--porcelain").stdout.strip())
    out = []
    for i, version in enumerate(rows):
        manifest = git("show", f"refs/tags/v{version}:Cargo.toml")
        if manifest.returncode != 0:
            if not (pending and i == len(rows) - 1):
                out.append(f"  ROADMAP.md's release {version} has no tag v{version} (V4)")
            continue
        stated = WORKSPACE_VERSION.search(manifest.stdout)
        if not stated or stated.group(1) != version:
            found = stated.group(1) if stated else "none"
            out.append(f"  tag v{version} is on a commit whose Cargo.toml states {found} (V4)")
    return out


def fuzzer(root: Path = ROOT, untrusted: list = UNTRUSTED_INPUT) -> list[str]:
    if not untrusted:
        return []
    manifest = root / "fuzz" / "Cargo.toml"
    if not manifest.is_file():
        return [f"  fuzz/Cargo.toml is missing, and UNTRUSTED_INPUT lists {', '.join(untrusted)} (T6)"]
    text = manifest.read_text()
    out = []
    if not re.search(r"^\[workspace\]", text, re.MULTILINE):
        out.append("  fuzz/Cargo.toml has no [workspace] table of its own (T6)")
    if not re.search(r"^\[\[bin\]\]", text, re.MULTILINE):
        out.append("  fuzz/Cargo.toml declares no target (T6)")
    for crate in untrusted:
        name, path = re.escape(crate), re.escape(f"../crates/{crate}")
        inline = rf'^{name}\s*=\s*\{{[^}}\n]*path\s*=\s*"{path}"'
        table = rf'^\[dependencies\.{name}\]\s*\n(?:[^\[\n].*\n)*?path\s*=\s*"{path}"'
        if not re.search(f"{inline}|{table}", text, re.MULTILINE):
            out.append(f"  {crate} reads untrusted input and fuzz/Cargo.toml does not depend on it (T6)")
    return out


def inline(root: Path = ROOT) -> list[str]:
    text = (root / "Cargo.toml").read_text()
    if re.search(r"^\[workspace\.dependencies\.[\w-]+\]", text, re.MULTILINE):
        return ["  Cargo.toml: write each workspace dependency inline, so its version can be "
                "checked (Rule 20)"]
    return []


EXACT = re.compile(r'^([\w-]+)\s*=\s*(?:"=|\{[^}\n]*\bversion\s*=\s*"=)', re.MULTILINE)


def exact_pins(root: Path = ROOT) -> list[str]:
    text = (root / "Cargo.toml").read_text()
    section = re.search(r"^\[workspace\.dependencies\]\s*$(.*?)(?=^\[|\Z)", text, re.MULTILINE | re.DOTALL)
    names = EXACT.findall(section.group(1)) if section else []
    return [f"  {name}: a workspace dependency is asked by a range, not an exact `=` version; "
            "Cargo.lock holds the version (Rule 20)" for name in names]


FUZZ_MANIFESTS = ("fuzz/Cargo.toml", "fuzz/accepted/Cargo.toml")


def fuzz_locks(root: Path = ROOT) -> list[str]:
    """Each fuzz manifest whose lock file does not hold what it resolves to."""
    out = []
    for manifest in FUZZ_MANIFESTS:
        run = subprocess.run(
            ["cargo", "metadata", "--locked", "--offline", "--format-version", "1",
             "--manifest-path", manifest],
            cwd=root, capture_output=True, text=True,
        )
        if run.returncode != 0:
            out.append(f"  {manifest}: its Cargo.lock is not current; refresh it with "
                       f"`cargo metadata --offline --manifest-path {manifest}` (T6)")
    return out


LOCKED = re.compile(r'^\[\[package\]\]\nname = "([^"]+)"\nversion = "([^"]+)"', re.MULTILINE)


def locked(path: Path) -> dict[str, set[str]]:
    """Each crate a lock file holds, with its versions."""
    out: dict[str, set[str]] = {}
    for name, version in LOCKED.findall(path.read_text()):
        out.setdefault(name, set()).add(version)
    return out


def fuzz_versions(root: Path = ROOT) -> list[str]:
    """Each crate a fuzz lock file holds at other versions than `Cargo.lock` does."""
    workspace = locked(root / "Cargo.lock")
    out = []
    for manifest in FUZZ_MANIFESTS:
        lock = (root / manifest).with_name("Cargo.lock")
        for name, versions in sorted(locked(lock).items()):
            if name in workspace and versions != workspace[name]:
                out.append(f"  {lock.relative_to(root)}: {name} {', '.join(sorted(versions))}, "
                           f"where Cargo.lock holds {', '.join(sorted(workspace[name]))}; "
                           f"`cargo update --manifest-path {manifest} -p {name} --precise "
                           "<the version>` (T6)")
    return out


def main() -> int:
    if sys.argv[1:] == ["--tags"]:
        failures = tags()
        print("\n".join(failures) if failures else "  PASS")
        return 1 if failures else 0
    failures = release_table() + cargo_config() + fuzzer() + inline() + exact_pins() \
        + fuzz_locks() + fuzz_versions()
    for pkg in metadata()["packages"]:
        failures += check_package(pkg)
    if failures:
        print("\n".join(failures))
        return 1
    print("  PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
