# stampo

A general-purpose shape engine in pure Rust. It evaluates parametric shape graphs into a
signed distance field for analysis, and into a mesh and a B-rep for making the part.

- **`stampo-param`**: the graph: shapes, patterns, transforms, Booleans, blends, shells,
  offsets, lattices and TPMS, their numbers given, or worked out from parameters.
- **`stampo`**: a graph as a narrow-band signed distance field on
  [brodo](https://github.com/akahmys/brodo)'s sparse grids, with Hermite data, meshes, the
  names of its faces, measurements, and derivatives by a parameter.
- **`stampo-brep`**: a graph's exact shapes as solids, written as STEP.

## State

stampo is under development. Its API changes between versions
([CHANGELOG.md](CHANGELOG.md)), it is not on crates.io, and its tests have run on macOS (arm64)
alone. [ROADMAP.md](ROADMAP.md) says where the work is, its known problems among it, and
[ARCHITECTURE.md](ARCHITECTURE.md) what the design is.

## How it is written

stampo is written by a human, its owner, together with AI coding agents, chiefly Claude Code.
The owner sets the direction, decides every rule and design question, and approves each
plan; the agents write code, tests and documents under the rules in [AGENTS.md](AGENTS.md).
Each commit Claude Code took part in names it as a co-author.

## Issues and pull requests

[Issues](https://github.com/akahmys/stampo/issues) are welcome: a bug with the steps that show
it and the result you expected, or a request. One is worked on once the owner labels it
`owner-approved`, and is closed by the owner. Report a vulnerability privately, as
[SECURITY.md](SECURITY.md) says.

Pull requests are not accepted, and only collaborators can open one: stampo must hold no code
derived from a project under a copyleft licence (AGENTS.md S1), and of code written elsewhere
that cannot be shown. A fix is written here from an issue's steps and expected result, never
from code the issue carries (AGENTS.md S4).

## Building

```bash
cargo build --workspace
cargo test --workspace
```

## Setting up a clone

This is for landing a change; building needs none of it. Start with [AGENTS.md](AGENTS.md).

1. Install the hooks:

   ```bash
   git config core.hooksPath scripts/hooks
   ```

   They scan each commit, check its message, and run the gate before each push
   (ADR-0021).

2. Install what the gate needs: `rustup` (it selects the toolchain pinned in
   `rust-toolchain.toml`), `cargo-deny`, `betterleaks` and `python3`; for the fuzzer, a
   nightly toolchain and `cargo-fuzz` (TESTING.md T6).
3. Write the personal rules, which match the owner's name and stay outside the repository
   (AUDITING.md §2), at `~/.config/betterleaks/personal.toml` or `$PERSONAL_LEAKS`.
4. Write the local list of forbidden sources, one name a line, at
   `~/.config/stampo/forbidden-sources` or `$STAMPO_FORBIDDEN_SOURCES` (AGENTS.md S2).
5. Run the gate:

   ```bash
   ./scripts/audit/verify_compliance.sh
   ```

## Licence

Licensed under either of [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.
