---
name: release-checklist
description: Use before committing a step, packaging SkillLock, or claiming any milestone done. Verification and honesty gate.
---

# Release checklist

Before calling anything done:

1. `cargo test` passes; `cargo build --release` succeeds warning-free.
2. Demo run recorded: lock examples, tamper one, `verify` fails with a
   clear diff; revoke, `verify` fails; restore, `verify` passes.
3. README matches actual CLI behaviour (run `--help` and compare).
4. BUILD_LOG.md updated: step, producer (human/OpenCode model),
   verification commands and results, decisions.
5. `graphify update .` run after structural changes.
6. No secrets, private keys, or personal data in the tree (`git status`
   reviewed file by file). No remote push without human instruction.
7. Limitations stated plainly wherever a claim is made.
