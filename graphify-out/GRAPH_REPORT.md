# Graph Report - skilllock  (2026-12-21)

## Corpus Check
- 39 files · ~22,713 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 4 file(s) not represented in the graph (top: (none) 2, .toml 1, .lock 1)

## Summary
- 387 nodes · 836 edges · 29 communities (17 shown, 12 thin omitted)
- Extraction: 88% EXTRACTED · 12% INFERRED · 0% AMBIGUOUS · INFERRED: 97 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `c036708a`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- commands.rs
- sign.rs
- cli.rs
- permissions.rs
- discover.rs
- steps
- SkillLock — agent guidance
- main.rs
- SkillLock
- clean-skill/SKILL.md
- poisoned-skill/SKILL.md
- ponytail-yagni/SKILL.md
- release-checklist/SKILL.md
- rust-quality/SKILL.md
- security-review/SKILL.md
- tdd-debugging/SKILL.md
- skilllock
- demo.sh
- hardening.rs
- steps
- Contributing
- Security policy
- pull_request_template.md
- deep.rs
- property.rs
- Skilllock
- install.sh

## God Nodes (most connected - your core abstractions)
1. `code()` - 24 edges
2. `project()` - 20 edges
3. `code()` - 20 edges
4. `Opts` - 19 edges
5. `infer()` - 19 edges
6. `project()` - 17 edges
7. `say!` - 15 edges
8. `run()` - 15 edges
9. `cmd_lock()` - 14 edges
10. `SkillEntry` - 14 edges

## Surprising Connections (you probably didn't know these)
- `fuzz_frontmatter_and_infer_40k()` --calls--> `infer()`  [INFERRED]
  tests/fuzz_harness.rs → src/permissions.rs
- `seed_lockfile()` --calls--> `infer()`  [INFERRED]
  tests/fuzz_harness.rs → src/permissions.rs
- `entry()` --references--> `SkillEntry`  [EXTRACTED]
  tests/property.rs → src/lockfile.rs
- `parse()` --references--> `Opts`  [EXTRACTED]
  src/main.rs → src/commands.rs
- `push_positional()` --references--> `Opts`  [EXTRACTED]
  src/main.rs → src/commands.rs

## Import Cycles
- 2-file cycle: `src/discover.rs -> src/lockfile.rs -> src/discover.rs`

## Communities (29 total, 12 thin omitted)

### Community 0 - "commands.rs"
Cohesion: 0.12
Nodes (39): abs_norm(), clean(), clean_path(), cmd_audit(), cmd_check_signature(), cmd_completions(), cmd_doctor(), cmd_keygen() (+31 more)

### Community 1 - "sign.rs"
Cohesion: 0.12
Nodes (22): digest_changes_with_content_and_path(), hash_file(), hex(), hex_roundtrip(), known_sha256_vector(), libc_o_nofollow(), sha256_hex(), skill_digest() (+14 more)

### Community 2 - "cli.rs"
Cohesion: 0.29
Nodes (14): audit_grades_poisoned_critical_and_exits_1(), COUNTER, json_output_modes(), lock_then_verify_passes(), missing_lockfile_is_usage_error(), revoke_makes_verify_fail(), run(), signing_roundtrip_and_tamper_detection() (+6 more)

### Community 3 - "permissions.rs"
Cohesion: 0.11
Nodes (30): SKILL_ROOTS, MAX_LOCKFILE_BYTES, o_nonblock(), valid_rel_path(), valid_rel_path_rejects_hostile_paths(), clean_skill_is_low(), contains_token(), CREDENTIAL_TOKENS (+22 more)

### Community 4 - "discover.rs"
Cohesion: 0.18
Nodes (13): collect_files(), load_skill(), MAX_DEPTH, MAX_FILES_PER_SKILL, rel_slash(), safe_component(), TEXT_CAP_PER_FILE, TEXT_CAP_TOTAL (+5 more)

### Community 5 - "steps"
Cohesion: 0.11
Nodes (17): jobs, test, os, name, on, name, run, shell (+9 more)

### Community 6 - "SkillLock — agent guidance"
Cohesion: 0.22
Nodes (8): Build log, Commands, Conventions, Definition of done (per step), graphify, Product spec (MVP), SkillLock — agent guidance, Stack and architecture

### Community 7 - "main.rs"
Cohesion: 0.29
Nodes (8): HELP, main(), parse(), print_out(), push_positional(), report_error(), run(), validate()

### Community 8 - "SkillLock"
Cohesion: 0.06
Nodes (29): Bugs found and fixed, Build log, OpenCode status, Release packaging, Scenario evidence (commands actually run), Step 0 — Setup (coordinator), Step 1 — Core CLI (coordinator, after OpenCode free-tier stall), Step 2 — Tests, demo, docs, CI (coordinator) (+21 more)

### Community 18 - "demo.sh"
Cohesion: 0.83
Nodes (3): expect(), demo.sh script, step()

### Community 19 - "hardening.rs"
Cohesion: 0.27
Nodes (26): add_skill(), case_colliding_files_refused(), cli_usage_errors(), code(), duplicate_names_across_roots_revoke_is_ambiguous(), empty_project(), fifo_inside_skill_refused_not_hung(), frontmatter_name_cannot_impersonate_another_skill() (+18 more)

### Community 20 - "steps"
Cohesion: 0.05
Nodes (33): runs-on, steps, strategy, GH_TOKEN, asset, os, target, jobs (+25 more)

### Community 21 - "Contributing"
Cohesion: 0.40
Nodes (4): Contributing, Develop, Pull requests, Rules

### Community 22 - "Security policy"
Cohesion: 0.40
Nodes (4): Reporting a vulnerability, Security policy, Supported versions, Threat model (summary)

### Community 23 - "pull_request_template.md"
Cohesion: 0.50
Nodes (3): Checklist, Test that proves it (failing before, passing after), What threat/bug does this address?

### Community 25 - "deep.rs"
Cohesion: 0.20
Nodes (32): add_skill(), atomic_temp_symlink_attack_does_not_redirect_write(), audit_truncation_floors_at_high(), bidi_spoofing_sanitised_in_output(), boolean_flags_reject_values_and_flags_do_not_swallow_flags(), code(), COUNTER, discovery_warnings_for_malformed_roots() (+24 more)

### Community 26 - "property.rs"
Cohesion: 0.18
Nodes (8): fuzz_binary_mutated_lockfiles_400(), fuzz_frontmatter_and_infer_40k(), fuzz_lockfile_parser_60k(), fuzz_unhex_20k(), mutate(), Rng, seed_lockfile(), COUNTER

## Knowledge Gaps
- **1 isolated node(s):** `skilllock`
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 127 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **12 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Lockfile` connect `commands.rs` to `permissions.rs`, `property.rs`?**
  _High betweenness centrality (0.020) - this node is a cross-community bridge._
- **Are the 22 inferred relationships involving `code()` (e.g. with `atomic_temp_symlink_attack_does_not_redirect_write()` and `audit_truncation_floors_at_high()`) actually correct?**
  _`code()` has 22 INFERRED edges - model-reasoned connections that need verification._
- **What connects `skilllock` to the rest of the system?**
  _1 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `commands.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.11990950226244344 - nodes in this community are weakly interconnected._
- **Why does `risk_rank()` connect `commands.rs` to `permissions.rs`, `property.rs`?**
  _High betweenness centrality (0.011) - this node is a cross-community bridge._
- **Are the 18 inferred relationships involving `code()` (e.g. with `case_colliding_files_refused()` and `cli_usage_errors()`) actually correct?**
  _`code()` has 18 INFERRED edges - model-reasoned connections that need verification._
- **Should `sign.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.12473118279569892 - nodes in this community are weakly interconnected._