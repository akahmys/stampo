#!/usr/bin/env python3
"""A rule's change measured with the whole gate on a copy (AGENTS.md, "Changing the rules").

    copy_gate.py MESSAGE_FILE

1. `<temporary directory>/stampino-copy-gate/` is made afresh, outside the tree so that the
   tree's own scans never read it: HEAD's tree by `git archive`, committed before any hook
   is installed, so that the hooks judge the change alone.
2. The hooks are installed, and the working tree's change against HEAD is brought in:
   tracked files by `git diff HEAD --binary`, untracked files not ignored copied with their
   mode. It is committed through the hooks with MESSAGE_FILE's text; a refusal stops here.
3. The gate runs in the copy through `timed.py --wait`, its whole output in
   `out/copy-gate.log`; its last line, its time and its loads are printed.

The working tree and its index are only read. The copy is always that one directory, so
that nothing else is removed. A copy's gate had run in the working tree once, a shell leaving a
list of paths one word so that the copy was never made (the retrospective of 2026-11-21).
Its exit status is the gate's, 1 when the copy's commit is refused, 2 when the copy is not
made.
"""

import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from common import ROOT

COPY = Path(tempfile.gettempdir()) / "stampino-copy-gate"
LOG = Path("out") / "copy-gate.log"
NO_HOOKS = ["-c", "core.hooksPath=/dev/null", "-c", "user.name=copy", "-c", "user.email=copy@copy"]


def git(cwd: Path, *args: str, stdin: bytes = None) -> subprocess.CompletedProcess:
    return subprocess.run(["git", *args], cwd=cwd, input=stdin, capture_output=True)


def make(root: Path, message: str, copy: Path = COPY) -> tuple:
    """The copy of `root`'s HEAD at `copy`, the working tree's change committed in it
    through its hooks: (status, what to say), status 0 when made."""
    shutil.rmtree(copy, ignore_errors=True)
    copy.mkdir(parents=True)
    archive = git(root, "archive", "HEAD")
    if archive.returncode != 0:
        return 2, "git archive failed"
    if subprocess.run(["tar", "-x", "-C", str(copy)], input=archive.stdout).returncode != 0:
        return 2, "the archive was not unpacked"
    for step in (("init", "-q"), ("add", "-A"), (*NO_HOOKS, "commit", "-q", "-m", "HEAD's tree")):
        if git(copy, *step).returncode != 0:
            return 2, f"git {' '.join(step)} failed in the copy"
    change = git(root, "diff", "HEAD", "--binary")
    if change.stdout and git(copy, "apply", "--binary", stdin=change.stdout).returncode != 0:
        return 2, "the working tree's change did not apply to the copy"
    others = git(root, "ls-files", "--others", "--exclude-standard", "-z").stdout.decode()
    for name in filter(None, others.split("\0")):
        target = copy / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(root / name, target)
    git(copy, "config", "core.hooksPath", "scripts/hooks")
    git(copy, "add", "-A")
    committed = subprocess.run(["git", "-c", "user.name=copy", "-c", "user.email=copy@copy",
                                "commit", "-q", "-F", "-"], cwd=copy, input=message.encode(),
                               capture_output=True)
    if committed.returncode != 0:
        said = (committed.stdout + committed.stderr).decode(errors="replace").strip()
        return 1, f"the copy's commit was refused: {said[-500:]}"
    return 0, f"made at {copy}, the change committed through the hooks"


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: copy_gate.py MESSAGE_FILE")
        return 2
    status, said = make(ROOT, Path(sys.argv[1]).read_text())
    print(f"  {said}")
    if status:
        return status
    copy = COPY
    with open(ROOT / LOG, "w") as log:
        gate = subprocess.run([sys.executable, "scripts/audit/timed.py", "--wait",
                               "./scripts/audit/verify_compliance.sh"], cwd=copy,
                              stdout=log, stderr=subprocess.STDOUT)
    lines = (ROOT / LOG).read_text().splitlines()
    shown = [l for l in lines if l.startswith("===") or " real " in l or l.startswith("timed: load")]
    print("\n".join(f"  {l.strip()}" for l in shown[-3:]))
    return gate.returncode


if __name__ == "__main__":
    sys.exit(main())
