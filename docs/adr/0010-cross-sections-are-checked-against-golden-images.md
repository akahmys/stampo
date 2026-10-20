# ADR-0010: Cross-sections are checked against golden images

- **Status**: Accepted
- **Date**: 2026-10-20

## Context

Whether a shape is the intended one is easiest to see in a cross-section, and an agent can
read an image. The design asked for cross-section PNGs of representative shapes to be kept
as the correct answer, and for the agent to inspect them as well as run the tests.

## Decision

- TESTING.md gained a Golden tier: a test in `crates/*/tests/` compares a cross-section with
  `crates/*/tests/golden/<name>.png` by decoded pixels, exactly. The bytes of the PNG are not
  compared, since an encoder's choices change them without changing the image.
- T7: a golden image is added or replaced only with the human's approval, after the agent
  has read both images and said what changed. Replacing the image is never how a failing
  test is fixed.
- `*.png` is marked binary in `.gitattributes`.

## Consequences

Exactness relies on bit-identical output (ADR-0014). A golden image that must change goes
through the human, like a loosened tolerance (T2).
