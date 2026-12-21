---
name: ponytail-yagni
description: Use before adding any feature, abstraction, dependency, or configuration to SkillLock. Least code, stdlib first, delete before adding.
---

# Ponytail / YAGNI

- The best code is no code. Solve the stated problem, not the imagined one.
- Stdlib before crates. Approved crates are listed in AGENTS.md; any new
  dependency needs a one-line justification in BUILD_LOG.md.
- No abstraction until the third real use. No config option without a user.
  No async, no plugin system, no framework for a CLI this size.
- Prefer deleting and simplifying over adding. If a change grows the diff
  without growing tested behaviour, shrink it.
- Boring and explicit beats clever. A senior reviewer should be able to
  audit every line that touches hashes, permissions, or signatures.
