# A spike's checklist

A spike (PLANNING.md §3) is planned with [plan.md](plan.md) and run by this list.

## Before it runs

1. [ ] **It measures the failure** the decision would prevent, not only a quantity that
   stands for it, its rule for deciding and its measure set before anything is measured.
   Each figure the rule sets against another is taken by the same measure as that one, at
   the same kind of point; a cause read and not measured decides nothing. A rule choosing
   a setting by a bound sets the margin it needs from the bound too, such as lying within
   half of it. A reference the figures are set against has its own error measured first,
   by two of its settings agreeing, and the rule's bounds lie above that error. A bound
   raised by the reference's error states first the most error it accepts of the
   reference; past that, the reference is mended, not the bound raised. A cause's
   measure counts every route by which the cause acts, not one mechanism of it, and the
   failures it leaves unexplained are counted before the rule decides. A spike to make
   something faster first places its time by a whole run's profile (macOS `sample`), and
   its rule bounds how the time grows between two sizes ten times apart at least, not a
   ratio at one size. A rule setting a ratio names the two measurements it compares, each
   mode and setting. Two modes' times are compared on the same work, the counts of what
   each makes equal, or the comparison says nothing of cost. A failure set down to
   rounding is shown so by computing it exactly from the inputs as stored, not by a trace
   in f64. A mode made of several parts, measured as one, is measured again with each part
   taken out alone before a decision takes the parts. The plan lists the properties the
   answer may depend on, such as an angle between faces, a face's kind, a corner where
   edges meet, a position against the lattice and the points the product will ask at (a
   voxel's centre, a crossing, any point a query names), and places a fixture varying each.
   Each fixture the rule decides on
   states the property it is chosen to exercise, and the program prints a figure showing
   that it does, a correction past a floor or a case past a bound, which the report
   quotes; a field's figures that the decision quotes are set against a reference worked
   out apart on every fixture whose figures it quotes, not on some.
2. [ ] **A spike weighing a replacement for a mechanism** measures it at each limit the code
   it replaces holds (`grep -rn 'const MAX_\|const DEFAULT' crates/*/src`), along the whole
   path the product takes it, built, checked and written, its time and memory stated; at
   each reason the mechanism's ADR records for its shape, each made a fixture; and with the
   nodes it meets above and around it, an operand of each kind and a shape within it; and on
   each row of the input boundary's probe that reaches it (`scripts/audit/boundary.py`), both
   run to their end. Where
   the replacement is a library's, the plan lists every way its public API gives the
   result, a function or an argument choosing another method, and each is measured or left
   out with why.
3. [ ] **A spike whose answer the product will rely on** runs through the product's own
   code where it exists, not a library alone. Its fixtures keep plane faces and radii off
   the lattice unless set against M_d, as a test's do ([plan.md](plan.md) item 4), and each
   is run at `HEAD` alone before any mode is set against it. What the report recommends runs
   the workspace's tests on the copy as one, every part of it together, or the report says
   which part they did not run (ADR-0042).
4. [ ] **A copy of the workspace** takes every committed file,
   `git archive HEAD | tar -x -C <dir>`, never directories chosen by hand, and a copied
   file it damages is copied again, not rebuilt. A spike built as a workspace of its own
   takes the repository's build at `HEAD`: its `rust-toolchain.toml`, its `Cargo.lock` as
   the start of its own, and its `Cargo.toml`'s `[profile.*]` sections (ADR-0023).

## Its run

5. [ ] **Its time and largest resident memory** are taken by `scripts/audit/timed.py`, on a
   quiet machine (TESTING.md T13); one that may pass a minute or 2 GB runs first on a
   smaller case. A report that quotes a time is measured by `spikes/<name>/run.sh`, run by
   `sh`: it makes the copy (`git archive` of its base, the patch, the build), first prints
   `## run.sh <its base's hash> <date>`, and runs every command it times one after the other,
   each written out, not held in a shell variable (`reports.py`). A `run.sh` that patches
   the product names its base, the commit its patch was written against, and copies that,
   not `HEAD`, so that a later change to the code it patches leaves it running as
   measured. A cost a test will pay is taken as the gate judges it, CPU, user and system
   (TESTING.md §4), not the wall clock alone: an area's test of 217.95 s of CPU (`79d1ae1`) had been
   found only on the prototype, its spike having timed the wall clock (ADR-0042). Each
   figure is quoted by the run whose load line names it.
6. [ ] **Its program prints every total** the report quotes; its whole output, as run for
   the report, is kept beside it as `OUTPUT.txt` (PLANNING.md §6 item 6). A run whose
   result led to its reference, its fixtures or its rule being changed keeps its whole
   output too, as `OUTPUT-<n>.txt` in the order run, and the report names what it led to.

## Its report, `REPORT.md`

7. [ ] What it answers (the question's number), the commit it ran against, and how to run
   it again: `sh spikes/<name>/run.sh >> spikes/<name>/OUTPUT.txt`, or command by command
   for a spike that quotes no time.
8. [ ] The rule for deciding and the measure, as set before measuring, and what they chose.
   A bound changed after measuring is confirmed on a case it was not chosen from before a
   test asserts it; until then the report and the ADR call it fitted to the measurement it
   was chosen from, and unconfirmed.
9. [ ] Its findings, each figure printed in `OUTPUT.txt`, the run's time, memory and load.
10. [ ] What it did not measure, so that no decision rests on it.
