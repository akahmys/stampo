# stampino

A general-purpose shape engine in pure Rust. It evaluates parametric shape graphs into an
SDF for analysis, and into a mesh and a B-rep for making the part.

[ROADMAP.md](ROADMAP.md) says where the work is, and [ARCHITECTURE.md](ARCHITECTURE.md)
what the design is. Contributors, human or agent, start with [AGENTS.md](AGENTS.md).

Licensed under either of [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.

## Setting up a clone

1. Install the hooks:

   ```bash
   git config core.hooksPath scripts/hooks
   ```

   They scan each commit, check its message, and run the gate before each push
   (ADR-0021).

2. Install what the gate needs: `rustup` (it selects the toolchain pinned in
   `rust-toolchain.toml`), `cargo-deny`, `betterleaks` and `python3`; for the fuzzer, a
   nightly toolchain and `cargo-fuzz` (TESTING.md T6). git needs credentials for the
   private brodo repository (`.cargo/config.toml` has cargo use them).
3. Write the personal rules, which match the owner's name and stay outside the repository
   (AUDITING.md §2), at `~/.config/betterleaks/personal.toml` or `$PERSONAL_LEAKS`.
4. Write the local list of forbidden sources, one name a line, at
   `~/.config/stampino/forbidden-sources` or `$STAMPINO_FORBIDDEN_SOURCES` (AGENTS.md S2).
5. Run the gate:

   ```bash
   ./scripts/audit/verify_compliance.sh
   ```

## Building

```bash
cargo build --workspace
cargo test --workspace
```
