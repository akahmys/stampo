#!/usr/bin/env python3
"""Checks on the workspace manifests (CODING.md Rules 4, 11, 13, 19, 20 and L1; TESTING.md V1, V3, T6).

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
8. Every git dependency in `[workspace.dependencies]` is pinned by a full commit `rev`, never
   a branch, so the same lock file is the same source (Rule 13); or, if `project.py`'s
   `TAG_PINNED` names it, by a release tag `vX.Y.Z` alone, `Cargo.lock` holding the full
   commit the tag resolved to (ADR-0005). Which repository is allowed is `deny.toml`'s to
   check.
9. No dependency in `[workspace.dependencies]` is asked by an exact version, `=`: a user's
   build could not resolve it beside another library asking the same crate by a range;
   `Cargo.lock` holds the versions (Rule 20, ADR-0005). `fuzz/` and `spikes/`, which no
   user builds, are not read.
10. `fuzz/Cargo.lock` and `fuzz/accepted/Cargo.lock` hold what their manifests resolve to,
   by `cargo metadata --locked --offline` on each: no build in the gate makes either, so a
   lock left without a crate the workspace has gained is otherwise found by no check (T6).
"""

import json
import re
import subprocess
import sys
from pathlib import Path

from project import LAYERS, TAG_PINNED, TOOLS, UNTRUSTED_INPUT

ROOT = Path(__file__).resolve().parent.parent.parent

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


def check_package(pkg: dict) -> list[str]:
    out = []
    name = pkg["name"]
    manifest = Path(pkg["manifest_path"])
    rel = manifest.parent.relative_to(ROOT)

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


def cargo_config() -> list[str]:
    out = []
    for path in [ROOT / ".cargo" / "config", ROOT / ".cargo" / "config.toml"]:
        if path.is_file() and "rustflags" in path.read_text():
            out.append(f"  {path.relative_to(ROOT)} sets rustflags (Rule 19)")
    return out


def release_table() -> list[str]:
    stated = WORKSPACE_VERSION.search((ROOT / "Cargo.toml").read_text())
    roadmap = (ROOT / "ROADMAP.md").read_text()
    section = roadmap.split("## 5. Releases", 1)[-1].split("\n## ", 1)[0]
    rows = RELEASE_ROW.findall(section)
    expected = rows[-1] if rows else "0.0.0"
    if not stated or stated.group(1) != expected:
        found = stated.group(1) if stated else "none"
        return [f"  Cargo.toml version {found}, ROADMAP.md's release table says {expected} (V3)"]
    return []


def fuzzer() -> list[str]:
    if not UNTRUSTED_INPUT:
        return []
    manifest = ROOT / "fuzz" / "Cargo.toml"
    if not manifest.is_file():
        return [f"  fuzz/Cargo.toml is missing, and UNTRUSTED_INPUT lists {', '.join(UNTRUSTED_INPUT)} (T6)"]
    text = manifest.read_text()
    out = []
    if not re.search(r"^\[workspace\]", text, re.MULTILINE):
        out.append("  fuzz/Cargo.toml has no [workspace] table of its own (T6)")
    if not re.search(r"^\[\[bin\]\]", text, re.MULTILINE):
        out.append("  fuzz/Cargo.toml declares no target (T6)")
    for crate in UNTRUSTED_INPUT:
        name, path = re.escape(crate), re.escape(f"../crates/{crate}")
        inline = rf'^{name}\s*=\s*\{{[^}}\n]*path\s*=\s*"{path}"'
        table = rf'^\[dependencies\.{name}\]\s*\n(?:[^\[\n].*\n)*?path\s*=\s*"{path}"'
        if not re.search(f"{inline}|{table}", text, re.MULTILINE):
            out.append(f"  {crate} reads untrusted input and fuzz/Cargo.toml does not depend on it (T6)")
    return out


GIT_DEP = re.compile(r"^([\w-]+)\s*=\s*\{([^}\n]*\bgit\s*=[^}\n]*)\}", re.MULTILINE)
FULL_REV = re.compile(r'\brev\s*=\s*"[0-9a-f]{40}"')
RELEASE_TAG = re.compile(r'\btag\s*=\s*"(v\d+\.\d+\.\d+)"')


def locked_by_tag(name: str, tag: str) -> bool:
    """Whether `Cargo.lock` holds `name` from a git source at `tag`, resolved to a full commit."""
    lock = (ROOT / "Cargo.lock").read_text()
    pattern = (rf'^name = "{re.escape(name)}"\n(?:[^\[\n].*\n)*?'
               rf'source = "git\+[^"?]+\?tag={re.escape(tag)}#[0-9a-f]{{40}}"')
    return re.search(pattern, lock, re.MULTILINE) is not None


def git_pins() -> list[str]:
    text = (ROOT / "Cargo.toml").read_text()
    out = []
    for name, body in GIT_DEP.findall(text):
        tag = RELEASE_TAG.search(body)
        if name in TAG_PINNED and tag and not re.search(r"\b(branch|rev)\s*=", body):
            if not locked_by_tag(name, tag.group(1)):
                out.append(f"  {name}: Cargo.lock holds no full commit for {tag.group(1)} (Rule 13)")
        elif not FULL_REV.search(body) or re.search(r"\b(branch|tag)\s*=", body):
            out.append(f"  {name}: a git dependency is pinned by a full commit rev, or a release "
                       "tag if TAG_PINNED names it (Rule 13)")
    if re.search(r"^\[workspace\.dependencies\.[\w-]+\]", text, re.MULTILINE):
        out.append("  Cargo.toml: write each workspace dependency inline, so its pin can be checked (Rule 13)")
    return out


EXACT = re.compile(r'^([\w-]+)\s*=\s*(?:"=|\{[^}\n]*\bversion\s*=\s*"=)', re.MULTILINE)


def exact_pins() -> list[str]:
    text = (ROOT / "Cargo.toml").read_text()
    section = re.search(r"^\[workspace\.dependencies\]\s*$(.*?)(?=^\[|\Z)", text, re.MULTILINE | re.DOTALL)
    names = EXACT.findall(section.group(1)) if section else []
    return [f"  {name}: a workspace dependency is asked by a range, not an exact `=` version; "
            "Cargo.lock holds the version (Rule 20)" for name in names]


FUZZ_MANIFESTS = ("fuzz/Cargo.toml", "fuzz/accepted/Cargo.toml")


def fuzz_locks() -> list[str]:
    """Each fuzz manifest whose lock file does not hold what it resolves to."""
    out = []
    for manifest in FUZZ_MANIFESTS:
        run = subprocess.run(
            ["cargo", "metadata", "--locked", "--offline", "--format-version", "1",
             "--manifest-path", manifest],
            cwd=ROOT, capture_output=True, text=True,
        )
        if run.returncode != 0:
            out.append(f"  {manifest}: its Cargo.lock is not current; refresh it with "
                       f"`cargo metadata --offline --manifest-path {manifest}` (T6)")
    return out


def main() -> int:
    failures = release_table() + cargo_config() + fuzzer() + git_pins() + exact_pins() \
        + fuzz_locks()
    for pkg in metadata()["packages"]:
        failures += check_package(pkg)
    if failures:
        print("\n".join(failures))
        return 1
    print("  PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
