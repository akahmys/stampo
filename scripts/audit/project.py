"""The project's own settings for the audit: the one file to edit when the crates change.

A crate is named by its package name, and its directory under `crates/` has the same name.
Changing this file is changing a rule (AGENTS.md, "Changing the rules").
"""

# The project's name. It names the local list of forbidden sources (AGENTS.md S2):
# `$<NAME>_FORBIDDEN_SOURCES`, upper-cased with `-` as `_`, or
# `~/.config/<NAME>/forbidden-sources`.
NAME = "stampo"

# CODING.md Rule 11. A crate may depend only on crates earlier in this list. `stampo-brep`
# evaluates the shapes it builds with `stampo` (ADR-0030).
LAYERS = [
    "stampo-param",
    "stampo",
    "stampo-brep",
]

# Tooling may depend on anything, and nothing may depend on it (Rule 11).
TOOLS = ["xtask"]

# Application crates: they may print (Rule 18) and use `anyhow` or `String` errors (Rule 8).
# `xtask` is always one.
APPLICATIONS = []

# Crates that read untrusted input, where indexing and slicing are banned (Rule 3).
# `stampo-param` reads serialized graphs (`stampo_param::read`), fuzzed by `read_graph`;
# `stampo-brep` reads what DRAWEXE gives back for a STEP file (`stampo_brep::take`),
# fuzzed by `read_output` (ADR-0018).
UNTRUSTED_INPUT = ["stampo-param", "stampo-brep"]

# CODING.md Rule 23: by crate, a module whose production code names nothing of the crate
# outside it and, of the crates the crate's manifest names, these alone, so that it can
# move to another crate as it is. `stampo`'s grid operations are to move to brodo
# (ADR-0053), and call the operations brodo already holds in its `pentola`, whose meshes are
# `colino`'s (ADR-0060).
SEALED = {"stampo": ("grid", ["brodo", "colino", "pentola", "thiserror"])}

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

# Spikes whose reports quote times their own programs measured, written before a report's
# times were checked against `timed.py`'s lines (`reports.py`, ADR-0039 D6).
REPORTS_BEFORE_TIMED = [
    "nearest-search",
    "q11-arris-common",
]

# Spikes whose reports quote times, written before a report's times were checked against
# the last `## run.sh` line its run printed (`reports.py`, ADR-0039 D6).
REPORTS_BEFORE_RUN = [
    "named-faces",
    "q10-tpms",
    "q12-placement",
    "q13-smooth",
    "q17-pole",
    "q18-curve-through-points",
    "q20-curve-knots",
    "q21-blend-tie",
    "q23-thickening-law",
    "q25-shell-normal",
    "q26-sheet-shell-normal",
    "q27-foot-search",
    "q3-redistance",
]

# Test binaries whose tests are ignored for needing OpenCASCADE's DRAWEXE, as
# (package, target): `tests.py` runs them with `--ignored` at the push stage when DRAWEXE is
# on the PATH, and at the version stage always, failing without it; those of
# `OPENCASCADE_VERSION_TESTS`, too long for the push stage's CPU limit, at the version
# stage alone (ADR-0040, the retrospective of 2026-11-21).
OPENCASCADE_TESTS = [
    ("stampo-brep", "acceptance_m4b"),
    ("stampo-brep", "names"),
    ("stampo-brep", "occt"),
    ("stampo-brep", "read"),
]
OPENCASCADE_VERSION_TESTS = [
    ("stampo-brep", "acceptance"),
    ("stampo-brep", "acceptance_m2_parts"),
]

# Test binaries needing nothing the repository lacks, too long for the push stage's CPU
# limit, as (package, target): `tests.py` leaves them unrun at the push stage, saying so,
# and runs them at the version stage under the version's limit (ADR-0040). Each is named
# with the measurement that put it here.
VERSION_TESTS = [
    # M1's impeller's area at a millimetre, 217.95 s of CPU (`timed.py`, load 1.69 1.70
    # 1.76 at the start, 2026-12-17; ADR-0058).
    ("stampo", "acceptance_m5_impeller"),
    # M1's casing's slope and visibility at a millimetre against arris's tessellation,
    # 98.36 s of CPU (`timed.py`, load 2.49 3.08 3.71 at the start, 2026-12-19; ADR-0058).
    ("stampo-brep", "acceptance_m5_slope_visibility"),
]

# The versions the audit's tools run, checked by `tools.py` (ADR-0003): cargo-fuzz at the
# version stage alone. stampo has no CI to install them; the owner installs these.
TOOL_VERSIONS = {
    "cargo-deny": "0.20.2",
    "betterleaks": "1.10.0",
    "cargo-fuzz": "0.13.2",
}


if __name__ == "__main__":
    import sys

    # `python3 scripts/audit/project.py LAYERS` prints a setting space-separated, for the shell.
    value = globals()[sys.argv[1]]
    print(value if isinstance(value, str) else " ".join(value))
