# A version's checklist

Before a version is set, after the milestone's units: the rules are TESTING.md's, named
here, not restated.

1. [ ] **The retrospective and refactoring** ([retrospective.md](retrospective.md)).
2. [ ] **The input boundary reviewed** (TESTING.md T10, ADR-0024), from the probe's times the
   gate's version stage prints (`boundary.py`), cases added for a way in the version added.
3. [ ] **Every fuzz target run 900 s with no finding** (TESTING.md T6), by the gate's
   version stage (`verify_compliance.sh --version`).
4. [ ] **The milestone's acceptance** as ROADMAP.md §2 states it.
5. [ ] **CHANGELOG.md**: each change that breaks a user since the last version, under the
   version, or "Nothing breaks a user" with what was added.
6. [ ] **brodo's record** in ROADMAP.md §1 against its tags and crates.io.
7. [ ] **The version** raised as TESTING.md V1 and V2 say, ROADMAP.md §5's row added (V3),
   the commit passing the gate's version stage (`verify_compliance.sh --version`,
   AUDITING.md §1) and tagged `v` + the version (V4), the tag pushed with
   `git push origin <tag>`.
