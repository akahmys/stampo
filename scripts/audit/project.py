"""The project's own settings for the audit: the one file to edit when the crates change.

A crate is named by its package name, and its directory under `crates/` has the same name.
Changing this file is changing a rule (AGENTS.md, "Changing the rules").
"""

# The project's name. It names the local list of forbidden sources (AGENTS.md S2):
# `$<NAME>_FORBIDDEN_SOURCES`, upper-cased with `-` as `_`, or
# `~/.config/<NAME>/forbidden-sources`.
NAME = "stampino"

# CODING.md Rule 11. A crate may depend only on crates earlier in this list. `stampino-brep`
# evaluates the shapes it builds with `stampino` (ADR-0030).
LAYERS = [
    "stampino-param",
    "stampino",
    "stampino-brep",
]

# Tooling may depend on anything, and nothing may depend on it (Rule 11).
TOOLS = ["xtask"]

# Application crates: they may print (Rule 18) and use `anyhow` or `String` errors (Rule 8).
# `xtask` is always one.
APPLICATIONS = []

# Crates that read untrusted input, where indexing and slicing are banned (Rule 3).
# `stampino-param` reads serialized graphs (`stampino_param::read`), fuzzed by `read_graph`;
# `stampino-brep` reads what DRAWEXE gives back for a STEP file (`stampino_brep::take`),
# fuzzed by `read_output` (ADR-0018).
UNTRUSTED_INPUT = ["stampino-param", "stampino-brep"]

# Git dependencies pinned by a release tag, `vX.Y.Z`, not a rev (Rule 13, ADR-0005): each
# asks its users to, so that crates in one process share one copy of its types; cargo tells
# a tag from a rev of the same commit apart (measured 2026-10-25).
# - brodo: its ADR-0040.
TAG_PINNED = ["brodo"]

# The targets the project is built for (Rule 12). Adding one is a claim that it is.
TARGETS = ["aarch64-apple-darwin", "x86_64-unknown-linux-gnu"]

# Spikes whose reports were written before a report was checked against its program's
# output, which they did not keep (`reports.py`, ADR-0023, the twentieth retrospective).
REPORTS_WITHOUT_OUTPUT = [
    "apex-arris",
    "lipschitz",
    "q2-truck-read",
    "q2-truck-write",
    "q6-thickening",
    "q7-arris",
    "q7-truck-boolean",
    "q8-arris-native",
    "q8-arris-write",
    "thin-walls",
]


if __name__ == "__main__":
    import sys

    # `python3 scripts/audit/project.py LAYERS` prints a setting space-separated, for the shell.
    value = globals()[sys.argv[1]]
    print(value if isinstance(value, str) else " ".join(value))
