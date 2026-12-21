---
name: security-review
description: Use when touching skill discovery, permission inference, lockfile parsing, signing, revocation, or any code that reads untrusted skill content. Supply-chain and injection review.
---

# Security review

SkillLock exists because skills are untrusted input. Review every change
against this list:

- Never execute, source, eval, or shell out to anything found in a skill.
  Skill content is data: read, hash, scan — nothing more.
- Path safety: reject `..` escapes and symlinks that leave the skill root;
  normalise paths before hashing so the same skill hashes identically
  everywhere.
- Parser safety: malformed frontmatter/lockfile must produce an actionable
  error, never a panic, never a silent pass. Verify must fail closed.
- Permission inference is heuristic: label it as inferred, show evidence
  (the matched line), and never present a clean audit as a guarantee.
- Secrets: private keys `0600`, gitignored, never logged, never in the
  lockfile. Signatures cover the exact lockfile bytes.
- Revocation and verify are security decisions: any ambiguity (missing
  file, unknown version, bad signature) is a failure, not a warning.
- No network access at runtime. No telemetry. No phoning home.
