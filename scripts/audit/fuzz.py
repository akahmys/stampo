#!/usr/bin/env python3
"""The fuzz round (TESTING.md T6, ADR-0039 D3), run by the gate's version stage.

    fuzz.py            every target 900 s
    fuzz.py SECONDS    every target that long, to try the round out

Each target in `fuzz/fuzz_targets/` runs from its corpus and seeds, with its dictionary
where it has one, by TESTING.md §3's command, one after another; then `fuzz/accepted`
counts the inputs of its corpus read as accepted. A target fails the round when:

- libFuzzer exits other than 0, a finding or a run that did not happen;
- a file appears under `fuzz/artifacts/<target>/`, a finding;
- its output names no run (`Done N runs`), so nothing was fuzzed;
- none of its corpus is read as accepted, so the target checks nothing past its refusals
  (ADR-0006), or the count is not read.

It prints each target's runs and accepted count, and fails, status 1, on any of these.
"""

import re
import subprocess
import sys
from pathlib import Path

from common import ROOT

SECONDS = 900
DONE = re.compile(r"^Done (\d+) runs", re.MULTILINE)
ACCEPTED = re.compile(r"^(\w+): (\d+) of (\d+) accepted$", re.MULTILINE)


def targets(root: Path = ROOT) -> list:
    return sorted(p.stem for p in (root / "fuzz" / "fuzz_targets").glob("*.rs"))


def command(target: str, seconds: int, root: Path = ROOT) -> list:
    """TESTING.md §3's command for `target`."""
    dictionary = root / "fuzz" / f"{target}.dict"
    options = [f"-dict=fuzz/{target}.dict"] if dictionary.is_file() else []
    return ["cargo", "+nightly", "fuzz", "run", "--fuzz-dir", "fuzz", "-a", "-O", target,
            f"fuzz/corpus/{target}", f"fuzz/seeds/{target}", "--", *options,
            f"-max_total_time={seconds}", "-timeout=60", "-rss_limit_mb=2048"]


def artifacts(target: str, root: Path = ROOT) -> set:
    directory = root / "fuzz" / "artifacts" / target
    return {p.name for p in directory.iterdir()} if directory.is_dir() else set()


def judged(target: str, status: int, output: str, found: set, counted: str) -> tuple:
    """The problems of one target's run, and its line: its exit status, libFuzzer's output,
    the artifacts it wrote, and `fuzz/accepted`'s output for its corpus."""
    problems = []
    runs = DONE.search(output)
    accepted = ACCEPTED.search(counted)
    if status != 0:
        problems.append(f"{target}: libFuzzer exited {status}")
    if found:
        problems.append(f"{target}: a finding written to fuzz/artifacts/{target}/: "
                        f"{', '.join(sorted(found))}")
    if not runs:
        problems.append(f"{target}: its output names no run, so nothing was fuzzed")
    if not accepted or accepted.group(1) != target:
        problems.append(f"{target}: its corpus's accepted inputs were not counted")
    elif accepted.group(2) == "0":
        problems.append(f"{target}: none of its corpus is accepted, so it checks nothing past "
                        "its refusals (ADR-0006)")
    line = (f"{target}: {runs.group(1) if runs else 'no'} runs, exit {status}, "
            f"{accepted.group(2) + ' of ' + accepted.group(3) if accepted else 'none'} accepted")
    return problems, line


def main() -> int:
    seconds = int(sys.argv[1]) if len(sys.argv) > 1 else SECONDS
    names = targets()
    if not names:
        print("  FAIL: fuzz/fuzz_targets holds no target")
        return 1
    problems = []
    for target in names:
        (ROOT / "fuzz" / "corpus" / target).mkdir(parents=True, exist_ok=True)
        before = artifacts(target)
        run = subprocess.run(command(target, seconds), cwd=ROOT, capture_output=True, text=True)
        found = artifacts(target) - before
        count = subprocess.run(["cargo", "run", "--quiet", "--release", "--manifest-path",
                                "fuzz/accepted/Cargo.toml", "--", target, f"fuzz/corpus/{target}"],
                               cwd=ROOT, capture_output=True, text=True)
        found_problems, line = judged(target, run.returncode, run.stdout + run.stderr, found,
                                      count.stdout)
        print(f"  {line}")
        problems += found_problems
    if problems:
        print("\n".join(f"  FAIL: {p}" for p in problems))
        return 1
    print(f"  PASS ({len(names)} targets, {seconds} s each)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
