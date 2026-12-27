# A retrospective's checklist

A retrospective and its refactoring (PLANNING.md §7) are planned with [plan.md](plan.md)
and done by this list.

## The retrospective

1. [ ] **Its units**: the commits since the last retrospective, their `Redone:` lines,
   ROADMAP.md §1's list since then, and the sessions that did them.
2. [ ] **What happened against the rules**: every claim a measurement later corrected, every
   check found passing without checking, every procedure redone, each with its evidence.
3. [ ] **A proposal for each**, a rule, a check or a procedure, put to the human with what it
   finds when run on the present tree, measured with the whole gate on a copy
   (AGENTS.md, "Changing the rules").
4. [ ] **What the human decides** rewrites the ADR on its topic, each in a commit of its own.
5. [ ] **brodo's record** in ROADMAP.md §1 set against its tags (`git ls-remote --tags`), its
   remote `HEAD` and crates.io, the new `HEAD` and what bears on stampo recorded. A
   dependency's version and source are stated in `Cargo.toml` and that record alone.
6. [ ] **The version stage's slow checks**, the fuzz round apart:
   `python3 scripts/audit/tests.py --version` and `python3 scripts/audit/boundary.py`, run
   on the retrospective's `HEAD`, each binary's CPU and each case's time and memory set
   against its limit and quoted in the retrospective's commit, so that a time grown past
   its limit is found within 5 units, not at the next version.
7. [ ] **ROADMAP.md §1**: its list emptied and its count of units set to 0.

## The refactoring

8. [ ] **The code the milestone changed so far**, `git diff <the last version's tag>..HEAD`
   over `crates/*/src`, read for:
   - duplication;
   - names that do not say what a thing is or does;
   - shapes that hide what code does: an overlong or deeply nested function, a bare value
     threaded where a type would say what it is, a flag argument, a case that cannot happen
     reported as an unrelated error;
   - code nothing needs;
   - comments the code no longer bears out.
9. [ ] **No behaviour and no public API changed** (PLANNING.md §7 item 2), the tests unchanged
   and the gate passing before and after. Code it changes that no `xtask bits write`
   reaches is held by a test shown to fail when that code is broken, named with the break,
   not said to be held by reading.
