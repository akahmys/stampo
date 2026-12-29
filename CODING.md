# Coding

> **Phase: implementation.** What code must satisfy. What to decide first is in
> [PLANNING.md](PLANNING.md); what to run afterwards is in [TESTING.md](TESTING.md).

"Production code" is everything under `crates/*/src/` and `xtask/src/` outside `#[cfg(test)]`.
An exception is written as Rule 19 says, and only where a rule allows one.
The crates each rule names (layers, application crates, crates that read untrusted input,
targets) are listed once, in [`scripts/audit/project.py`](scripts/audit/project.py).

## 1. Rules

| Rule | Requirement | Enforced by |
| :--- | :--- | :--- |
| **1** | A function is at most 50 lines. Exception: by `#[expect]` | clippy `too_many_lines` |
| **2** | No `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!`, `unimplemented!`, `assert!`, `assert_eq!` or `assert_ne!` in production code. Use `?` and typed errors; state an invariant with `debug_assert!`. Exception: by `#[expect]`, with a reason that states the invariant | clippy, and `scripts/audit/source.py` for the asserts |
| **3** | No indexing or slicing (`a[i]`, `&a[i..j]`) in the production code of a crate that reads untrusted input (`UNTRUSTED_INPUT`). Elsewhere code may index through ids validated when they were made. Such a crate is also fuzzed (TESTING.md T6) | clippy `indexing_slicing`, in the audit |
| **4** | No `unsafe`, and so no `static mut`. Exception: one place, by ADR (PLANNING.md §2) | rustc `unsafe_code = "forbid"`; the audit fails a crate that does not inherit the workspace lints |
| **5** | A structural absence is a type, not a sentinel or an `Option` | the human's review |
| **6** | No `HashMap` or `HashSet`: their iteration order varies between runs. Use `BTreeMap`, `BTreeSet` or a `Vec` | clippy `disallowed_types` |
| **7** | No wildcard arm (`_ =>`) in a `match` over an enum, so a new variant breaks every decision on it. Exception: an external `#[non_exhaustive]` enum, by `#[expect]` | clippy `wildcard_enum_match_arm` and `match_wildcard_for_single_variants` |
| **8** | Library crates return typed errors (`thiserror`). No `Result<_, String>` and no `anyhow`, except in an application crate (`APPLICATIONS`) and `xtask` | `scripts/audit/source.py --errors`, its strings and comments blanked |
| **9** | No error discarded: no `let _ =` on a `#[must_use]` value, no `filter_map(Result::ok)` | clippy `let_underscore_must_use`; `scripts/audit/source.py --errors` |
| **10** | `cargo fmt --all --check` passes; the build and clippy's default lints give no warning (`too_many_arguments` may be excepted); every public item has a doc comment, and every doc link resolves, a private item's too | the audit: `cargo fmt`, `cargo clippy -D warnings` with rustc `missing_docs`, `cargo doc -D warnings`, without the private items and with them |
| **11** | A crate depends only on crates below it in `LAYERS`, in every dependency kind. `xtask` may depend on anything; nothing depends on it | `scripts/audit/workspace.py` |
| **12** | Pure Rust: no dependency compiles C or C++ (none pulls `cc`) for any of `TARGETS`. Exception: by ADR, naming the crate that compiles C | `cargo tree`, in the audit |
| **13** | A dependency's licence is on `deny.toml`'s allow-list, which holds permissive licences only (ADR-0005); it has no known advisory but those `deny.toml`'s `ignore` lists with their reason, each recorded in ADR-0005, and it comes from crates.io, `deny.toml`'s `allow-git` empty (ADR-0005) | `cargo deny check` |
| **14** | No secret, no personal data, and no path outside the project (absolute or relative) is committed | betterleaks over contents and names, and `scripts/audit/paths.py` for relative paths and PNG text ([AUDITING.md](AUDITING.md) §2) |
| **15** | No recursion in production code; walk with an explicit stack (`Vec`). Exception: `// Bounded recursion: <the bound>` among the comments above the `fn`, naming what limits the depth | `scripts/audit/source.py`, from a call graph built on names, a function taking `self` apart from one that does not: it misses recursion through closures and trait objects |
| **16** | Every loop that iterates toward a condition (a retry, a convergence, a poll) stops at a maximum count from its configuration, and ending without reaching the condition is a typed result | clippy `infinite_loop` catches a loop with no exit; the bound itself, the human's review |
| **17** | No `as` cast that can truncate, wrap or lose the sign (use `try_from`), and no `==` or `!=` between two floats (comparing with a literal zero is allowed). Exception: by `#[expect]` | clippy `cast_possible_truncation`, `cast_possible_wrap`, `cast_sign_loss`, `float_cmp` |
| **18** | No `dbg!` and no `print!`-family macros. An application crate and `xtask` may print, by a crate-level `#![expect]` | clippy `dbg_macro`, `print_stdout`, `print_stderr`; `scripts/audit/source.py` for where |
| **19** | An exception is `#[expect(lint, reason = "…")]`, never `#[allow]`, so it fails once nothing needs it. It covers only the lints of Rules 1, 2, 7, 10 (`too_many_arguments`), 17 and 18. No `rustflags` in a cargo configuration | clippy `allow_attributes`, `allow_attributes_without_reason`; `scripts/audit/source.py` for the lint list; `scripts/audit/workspace.py` for `rustflags`, and the audit runs with `RUSTFLAGS` empty |
| **20** | Every dependency is declared once in `[workspace.dependencies]` and inherited with `workspace = true`, asked by a range, never an exact `=` version: a user's build could not resolve an exact pin beside another library asking the same crate by a range, and `Cargo.lock` holds the versions (ADR-0005). A new external dependency is approved by the human before it is added. A lockfile is never regenerated: where names change, they are replaced in the old one and cargo resolves only what it must, so that no unrelated version moves | `scripts/audit/workspace.py`; the approval, the human's; the lockfile, **nothing** |
| **21** | Input or an option the project does not support is a typed error that names it, never a silent default | the human's review |
| **22** | Parallel code gives the same bits as serial code: results are combined in an order fixed by the input (an index, a key), never in the order threads finish | the determinism tests (TESTING.md §1), for what they evaluate; the rest, the human's review |
| **23** | A sealed module (`SEALED`) names, in its production code, nothing of its crate outside it, by `crate::` or `super::`, and of the crates its crate's manifest names those `SEALED` allows alone, so that it can move to another crate as it is: `stampo`'s `grid`, its grid operations, with `brodo`, its `colino` and `pentola`, and `thiserror` (ADR-0053, ADR-0060) | `scripts/audit/source.py`, its strings and comments blanked; a `super::` within an inline module and a path a macro builds, **nothing** |

## 2. Where files go

The directories are listed in ARCHITECTURE.md §3.

| Rule | Requirement | Enforced by |
| :--- | :--- | :--- |
| **L1** | Every workspace member is in `crates/`, or is `xtask/`. `spikes/` and `fuzz/` are never members (ADR-0006) | `scripts/audit/workspace.py` |
| **L2** | Output, and the environments tools build (a Python virtual environment and the like), go under `target/` or `out/`, both git-ignored | nothing; the audit's document and secret scans skip only those directories and the fuzzer's own files, and fail on files elsewhere |
| **L3** | The root holds the documents AGENTS.md lists, the licence files, workspace and tool configuration, `.claude/settings.json` and `.agents/hooks.json`. A new root directory is added to ARCHITECTURE.md §3 | nothing |
| **L4** | A script lives in `scripts/audit/` (checks), `scripts/hooks/` (git, Claude Code and Antigravity hooks), or is an `xtask` subcommand; a spike's measurements run from its `spikes/<name>/run.sh`, not executable (TESTING.md T13) | `scripts/audit/paths.py`: no tracked file outside `scripts/` a script by its suffix or mode, but `spikes/<name>/run.sh` not executable (ADR-0039 D6); a script written in another language, **nothing** |
