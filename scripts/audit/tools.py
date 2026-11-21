#!/usr/bin/env python3
"""The audit's tools run the versions `project.TOOL_VERSIONS` states (ADR-0003).

    tools.py             cargo-deny and betterleaks
    tools.py --version   and cargo-fuzz, which the version stage's fuzz round runs

A tool's version changes what the gate finds on the same commit: cargo-deny's advisories
and betterleaks' rules are its own. stampino has no CI whose installs could hold the
versions, as brodo's does, so `project.py` holds them, beside the rest of the audit's
settings, and the gate fails when a tool runs another, or none (the retrospective of
2026-11-21). rustc's is `rust-toolchain.toml`'s, checked apart.
"""

import subprocess
import sys

from project import TOOL_VERSIONS

# How each tool says its version, and which word of its first line is the version.
ASKED = {
    "cargo-deny": (["cargo", "deny", "--version"], 1),
    "betterleaks": (["betterleaks", "version"], 0),
    "cargo-fuzz": (["cargo", "+nightly", "fuzz", "--version"], 1),
}
VERSION_STAGE = {"cargo-fuzz"}


def running(tool: str) -> str:
    """The version `tool` says it is, or an empty string if it says none."""
    command, word = ASKED[tool]
    try:
        said = subprocess.run(command, capture_output=True, text=True, timeout=60).stdout
    except (OSError, subprocess.TimeoutExpired):
        return ""
    words = (said.splitlines() or [""])[0].split()
    return words[word] if len(words) > word else ""


def mismatched(pinned: dict, found: dict) -> list:
    """Each tool of `pinned` whose version in `found` is not the one stated."""
    return [f"{tool} {found.get(tool) or 'none'} runs, project.py states {version}"
            for tool, version in sorted(pinned.items()) if found.get(tool) != version]


def main() -> int:
    version = sys.argv[1:] == ["--version"]
    if sys.argv[1:] not in ([], ["--version"]):
        print("usage: tools.py [--version]")
        return 2
    pinned = {t: v for t, v in TOOL_VERSIONS.items() if version or t not in VERSION_STAGE}
    unknown = sorted(set(pinned) - set(ASKED))
    if unknown:
        print(f"  FAIL: no way to ask the version of {unknown}")
        return 2
    failures = mismatched(pinned, {tool: running(tool) for tool in pinned})
    if failures:
        print("\n".join(f"  FAIL: {f}" for f in failures))
        return 1
    print("  PASS (" + ", ".join(f"{t} {v}" for t, v in sorted(pinned.items())) + ")")
    return 0


if __name__ == "__main__":
    sys.exit(main())
