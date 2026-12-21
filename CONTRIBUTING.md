# Contributing

SkillLock is a security tool; correctness and honest limitations matter
more than features.

## Develop

```sh
cargo test                     # full suite (unit + integration + hardening)
cargo fmt --check
cargo clippy --all-targets -- -D warnings
./scripts/demo.sh              # end-to-end demo (build release first)
```

## Rules

- Test-first for behaviour changes: reproduce the bug with a failing test
  in `tests/` before fixing it. Adversarial cases belong in
  `tests/hardening.rs`.
- No new dependency without a one-line justification in BUILD_LOG.md.
  Current set: `sha2`, `serde`, `serde_json`, `ed25519-dalek`, `getrandom`.
- No panics on user input. Errors name the file/skill and the fix.
- Treat all skill content as untrusted data: never execute it, sanitise it
  in output, fail closed on anything ambiguous.
- No network access at runtime, ever. No telemetry.
- Update README/CHANGELOG/BUILD_LOG when user-visible behaviour changes.

## Pull requests

Keep them small and single-purpose. CI must pass on Linux, macOS, and
Windows. Explain the threat or bug your change addresses and the test that
proves it.
