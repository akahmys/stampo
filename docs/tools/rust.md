# Rust's toolchain, as run

What running rustc, rustdoc and cargo has shown of their behaviour, past their
documentation. It is read before a plan relies on them, and added to after (PLANNING.md
§6). Each entry names the toolchain it was seen on, the date and where.

## Doctests

- A `compile_fail` doctest passes whatever error stops it compiling: written
  `compile_fail,E0599` for a snippet failing with E0308, it passed. The error code is not
  checked on a stable toolchain, so a `compile_fail` doctest is shown to fail for its reason
  by a compiling twin beside it, differing from it in what it tests alone (rustc 1.98.1,
  2026-11-07, `crates/stampino-brep/src/lib.rs`, `brep`'s doctests).
- `cargo test` names a failed `compile_fail` doctest `<file> - <item> (line <n>) - compile
  fail` on its `test … FAILED` line, and heads its report `---- <file> - <item> (line <n>)
  stdout ----`, without ` - compile fail`; `scripts/audit/break_once.py` reads the report
  under the name without it (rustc 1.98.1, 2026-11-07, the same doctest broken to compile).
