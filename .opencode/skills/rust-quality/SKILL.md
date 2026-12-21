---
name: rust-quality
description: Use when writing or reviewing Rust in SkillLock — modules, error handling, CLI parsing, hashing, serde lockfile code.
---

# Rust quality

- Small modules, small functions, core logic free of printing; `main.rs`
  and `commands.rs` own all output formatting.
- Errors are values with context: name the file, skill, and fix. No
  `unwrap`/`expect` on user input or IO; where provably safe, comment why.
- Determinism: sort paths and skills; BTreeMap over HashMap anywhere order
  reaches output or hashes.
- Borrow before cloning; clone only where ownership genuinely simplifies.
  No `unsafe`. No async. No global mutable state.
- `cargo build` warning-free, `cargo test` green, `cargo fmt` clean,
  clippy `-D warnings` when available.
- Public behaviour changes need tests first (see tdd-debugging skill).
