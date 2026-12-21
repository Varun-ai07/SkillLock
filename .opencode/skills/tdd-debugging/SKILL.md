---
name: tdd-debugging
description: Use when implementing or fixing SkillLock core logic (hashing, discovery, lockfile, verify, permissions, revocation, signing), or when a test or demo run fails. Test-first, reproduce before fixing.
---

# TDD and debugging

1. Reproduce first: write the smallest failing test that shows the bug or
   missing behaviour. Run it and read the actual failure output.
2. Fix the smallest thing that makes it pass. No drive-by refactors.
3. Run the full suite (`cargo test`), not just the new test.
4. For CLI behaviour, also run the binary end to end and check exit codes:
   0 ok, 1 verification failure, 2 usage/IO error.
5. Never claim a fix works without showing the passing run. If a test is
   flaky, say so and find out why — do not retry until green.
6. Fixtures live in `examples/` and `tests/`; never execute skill content
   from fixtures, only read and hash it.
