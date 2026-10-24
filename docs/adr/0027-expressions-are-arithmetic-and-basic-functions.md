# ADR-0027: Expressions are arithmetic and basic functions

- **Status**: Accepted
- **Date**: 2026-10-24

## Context

Scalar nodes compute a value from parameters, such as a pattern's angle from its count of
blades (ARCHITECTURE.md §4.1). What their language covers was open (Q4), needed before
templates pass parameters in.

## Decision

The human decided as proposed: arithmetic and basic functions only.

- Numbers written out, references to parameters, `+`, `−`, `×`, `÷`, unary `−` and
  parentheses.
- The functions `sqrt`, `abs`, `min`, `max`, `pow`, `exp`, `ln`, `sin`, `cos`, `tan`,
  `asin`, `acos`, `atan` and `atan2`, and the constant `pi`.
- No branches, loops, definitions or text: what goes beyond is the `rhai` escape hatch
  (ARCHITECTURE.md §4.6, Q5).

## Amendment (2026-10-24, reading and writing)

`stampo_param::Expression` reads the language by the shunting-yard algorithm into a
program in postfix order, iteratively: unary minus binds tighter than `×` and `÷`, which
bind tighter than `+` and `−`, each left-associative. Untrusted, it is bounded at 4096
bytes, 1024 tokens and 64 parentheses deep, and fuzzed by `parse_expression`. The plan
wrote an expression back fully parenthesized; the fuzzer found within seconds that a chain
of negations read within the limits then nested past them and was refused when read back,
and a chain of 500 additions would too. The human decided that an expression is written
back as the text it was read from; two are equal when their programs are, however spaced.

## Consequences

An expression is a pure function of its parameters, so it is canonicalized, hashed and,
over `Scalar`, differentiated like any node (ADR-0014, ADR-0015).
