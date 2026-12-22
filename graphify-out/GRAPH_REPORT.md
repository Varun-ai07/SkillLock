# Graph Report - skilllock  (2026-12-21)

## Corpus Check
- 53 files · ~51,489 words
- Verdict: corpus is large enough that graph structure adds value.
- Unclassified: 5 file(s) not represented in the graph (top: (none) 3, .toml 1, .lock 1)

## Summary
- 630 nodes · 1229 edges · 42 communities (30 shown, 12 thin omitted)
- Extraction: 90% EXTRACTED · 10% INFERRED · 0% AMBIGUOUS · INFERRED: 118 edges (avg confidence: 0.85)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `00963ecb`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- commands.rs
- sign.rs
- cli.rs
- permissions.rs
- OpenCode plugin + skills protocol — hook research
- steps
- SkillLock — agent guidance
- tests/hooks.rs
- README.md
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
- make-sbom.py
- Claude Code hooks protocol — official-docs research
- Build log
- pull_request_template.md
- deep.rs
- property.rs
- Skilllock
- install.sh
- src/hooks.rs
- SkillLock v0.3.0 — launch checklist
- make-social-preview.py
- SkillLock launch announcement drafts
- SkillLock v0.3.0 — `package-lock` for AI agent skills
- README research — what we borrowed and why
- SkillLock — GitHub repo metadata pack
- steps
- SkillLock v0.3.0 — launch summary (one page)
- updates
- include
- build
- with

## God Nodes (most connected - your core abstractions)
1. `Opts` - 29 edges
2. `code()` - 24 edges
3. `project()` - 20 edges
4. `code()` - 20 edges
5. `infer()` - 19 edges
6. `fixture()` - 19 edges
7. `project()` - 17 edges
8. `say!` - 15 edges
9. `SkillEntry` - 15 edges
10. `Lockfile` - 15 edges

## Surprising Connections (you probably didn't know these)
- `fuzz_frontmatter_and_infer_40k()` --calls--> `infer()`  [INFERRED]
  tests/fuzz_harness.rs → src/permissions.rs
- `seed_lockfile()` --calls--> `infer()`  [INFERRED]
  tests/fuzz_harness.rs → src/permissions.rs
- `entry()` --references--> `SkillEntry`  [EXTRACTED]
  tests/property.rs → src/lockfile.rs
- `cmd_integrate()` --calls--> `home_dir()`  [INFERRED]
  src/hooks.rs → src/commands.rs
- `cmd_hook()` --calls--> `clean()`  [INFERRED]
  src/hooks.rs → src/commands.rs

## Import Cycles
- 2-file cycle: `src/discover.rs -> src/lockfile.rs -> src/discover.rs`

## Communities (42 total, 12 thin omitted)

### Community 0 - "commands.rs"
Cohesion: 0.11
Nodes (44): abs_norm(), clean(), clean_path(), cmd_audit(), cmd_check_signature(), cmd_completions(), cmd_doctor(), cmd_keygen() (+36 more)

### Community 1 - "sign.rs"
Cohesion: 0.08
Nodes (35): collect_files(), discover(), discover_fast(), discover_from(), discover_global(), discover_global_fast(), Discovery, load_skill() (+27 more)

### Community 2 - "cli.rs"
Cohesion: 0.34
Nodes (13): audit_grades_poisoned_critical_and_exits_1(), COUNTER, json_output_modes(), lock_then_verify_passes(), missing_lockfile_is_usage_error(), revoke_makes_verify_fail(), run(), signing_roundtrip_and_tamper_detection() (+5 more)

### Community 3 - "permissions.rs"
Cohesion: 0.07
Nodes (41): GLOBAL_SKILL_ROOTS, SKILL_ROOTS, FileEntry, MAX_LOCKFILE_BYTES, o_nonblock(), valid_rel_path(), valid_rel_path_rejects_hostile_paths(), validate_caps_are_enforced() (+33 more)

### Community 4 - "OpenCode plugin + skills protocol — hook research"
Cohesion: 0.04
Nodes (45): 1. Does Codex support hooks? Events, stability, exact config, 2. Blocking semantics: exit codes, JSON decisions, stderr, 3. Stdin payload fields, 4. Skills in Codex: discovery, loading, hook events, 5. Trust / security model, Discovery directories (documented), Events (14 documented), Exit codes (+37 more)

### Community 5 - "steps"
Cohesion: 0.11
Nodes (17): jobs, test, os, name, on, name, run, shell (+9 more)

### Community 6 - "SkillLock — agent guidance"
Cohesion: 0.22
Nodes (8): Build log, Commands, Conventions, Definition of done (per step), graphify, Product spec (MVP), SkillLock — agent guidance, Stack and architecture

### Community 7 - "tests/hooks.rs"
Cohesion: 0.21
Nodes (27): COUNTER, Fixture, fixture(), global_skills_must_be_pinned_or_hook_blocks(), hook(), hook_allows_clean_and_blocks_modified(), hook_blocks_agent_self_approval_via_bash(), hook_blocks_revoked_missing_corrupt_and_bad_sig() (+19 more)

### Community 8 - "README.md"
Cohesion: 0.05
Nodes (36): 0.1.0 — initial MVP, 0.2.0 — hardening release, 0.3.0 — deep-verification release, 0.4.0 — harness runtime enforcement, Changelog, Contributing, Develop, Pull requests (+28 more)

### Community 18 - "demo.sh"
Cohesion: 0.83
Nodes (3): expect(), demo.sh script, step()

### Community 19 - "hardening.rs"
Cohesion: 0.25
Nodes (27): add_skill(), case_colliding_files_refused(), cli_usage_errors(), code(), duplicate_names_across_roots_revoke_is_ambiguous(), empty_project(), err(), fifo_inside_skill_refused_not_hung() (+19 more)

### Community 20 - "make-sbom.py"
Cohesion: 0.15
Nodes (6): name, on, push, permissions, contents, tags

### Community 21 - "Claude Code hooks protocol — official-docs research"
Cohesion: 0.08
Nodes (26): 1. Hook events: SessionStart, PreToolUse — timing and stdin JSON, 2. Blocking semantics: exit codes and JSON decisions, 3. `settings.json` schema for hooks, 4. The Skill tool and how skills load, 5. Skill directories, 6. Environment variables passed to hooks, Claude Code hooks protocol — official-docs research, Common stdin fields (all events) (+18 more)

### Community 22 - "Build log"
Cohesion: 0.08
Nodes (24): Bugs found and fixed, Build log, Final state, Hostile/chaos/fuzz/property/mutation evidence (coordinator), OpenCode evidence (workstream A), OpenCode status, Release packaging, Scenario evidence (commands actually run) (+16 more)

### Community 23 - "pull_request_template.md"
Cohesion: 0.50
Nodes (3): Checklist, Test that proves it (failing before, passing after), What threat/bug does this address?

### Community 25 - "deep.rs"
Cohesion: 0.19
Nodes (32): add_skill(), atomic_temp_symlink_attack_does_not_redirect_write(), audit_truncation_floors_at_high(), bidi_spoofing_sanitised_in_output(), boolean_flags_reject_values_and_flags_do_not_swallow_flags(), code(), COUNTER, discovery_warnings_for_malformed_roots() (+24 more)

### Community 26 - "property.rs"
Cohesion: 0.12
Nodes (13): duplicate_keys_first_wins_and_bom_tolerated(), Frontmatter, parse(), parses_name_and_description(), unterminated_frontmatter_is_ignored(), fuzz_binary_mutated_lockfiles_400(), fuzz_frontmatter_and_infer_40k(), fuzz_lockfile_parser_60k() (+5 more)

### Community 29 - "src/hooks.rs"
Cohesion: 0.16
Nodes (21): cmd_hook(), cmd_integrate(), codex_hooks_disabled(), harness_arg(), HARNESSES, hook_handler(), is_shell_tool(), is_trust_file() (+13 more)

### Community 30 - "SkillLock v0.3.0 — launch checklist"
Cohesion: 0.15
Nodes (12): 0. Decisions needed first (5), 10. Rollback / unpublish notes, 1. Pre-flight (local, before any push), 2. Create the repository, 3. Repo settings and security features, 4. First CI verification (the macOS/Windows proof), 5. Tag and release v0.3.0, 6. crates.io (if decision 3 is yes) (+4 more)

### Community 31 - "make-social-preview.py"
Cohesion: 0.27
Nodes (3): font(), main(), tracked()

### Community 32 - "SkillLock launch announcement drafts"
Cohesion: 0.22
Nodes (8): dev.to / Hashnode article outline, Hacker News — Show HN, LinkedIn post, Product Hunt, Reddit r/programming — no launch post; technical write-up only, Reddit r/rust — caution, likely removal as a launch post, SkillLock launch announcement drafts, X / Twitter thread (6 posts)

### Community 33 - "SkillLock v0.3.0 — `package-lock` for AI agent skills"
Cohesion: 0.22
Nodes (8): Assets, Honest limitations, Install, See it refuse, SkillLock v0.3.0 — `package-lock` for AI agent skills, Upgrade notes, Verification evidence, What's included

### Community 34 - "README research — what we borrowed and why"
Cohesion: 0.22
Nodes (8): Developer platforms, Pattern synthesis — the moves that matter for SkillLock, README research — what we borrowed and why, Repositories studied, Rust CLI tools, Security, supply-chain, and agent tools, Sources, What we deliberately did not copy

### Community 35 - "SkillLock — GitHub repo metadata pack"
Cohesion: 0.25
Nodes (7): Description (pick one; ≤350 chars), Other settings (see checklist for sequence), Repository name, SkillLock — GitHub repo metadata pack, Social preview, Topics (20 max — use all 20), Website field

### Community 36 - "steps"
Cohesion: 0.36
Nodes (8): steps, GH_TOKEN, steps, env, name, run, shell, uses

### Community 37 - "SkillLock v0.3.0 — launch summary (one page)"
Cohesion: 0.29
Nodes (6): Risks, plainly, Sequence once you say go, SkillLock v0.3.0 — launch summary (one page), The 5 decisions/actions only you can make, Verified locally for real (this pass), What's in the launch kit (`docs/launch/`)

### Community 38 - "updates"
Cohesion: 0.29
Nodes (6): interval, updates, directory, package-ecosystem, schedule, version

### Community 39 - "include"
Cohesion: 0.29
Nodes (7): strategy, asset, os, target, include, fail-fast, matrix

### Community 40 - "build"
Cohesion: 0.33
Nodes (6): runs-on, jobs, build, publish, needs, runs-on

### Community 41 - "with"
Cohesion: 0.33
Nodes (6): with, merge-multiple, name, path, targets, toolchain

## Knowledge Gaps
- **1 isolated node(s):** `skilllock`
  These have ≤1 connection - possible missing edges or undocumented components. (Counts symbols only; 263 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **12 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `Claude Code hooks protocol — official-docs research` connect `Claude Code hooks protocol — official-docs research` to `OpenCode plugin + skills protocol — hook research`?**
  _High betweenness centrality (0.018) - this node is a cross-community bridge._
- **Are the 22 inferred relationships involving `code()` (e.g. with `atomic_temp_symlink_attack_does_not_redirect_write()` and `audit_truncation_floors_at_high()`) actually correct?**
  _`code()` has 22 INFERRED edges - model-reasoned connections that need verification._
- **What connects `skilllock` to the rest of the system?**
  _1 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `commands.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.11340852130325814 - nodes in this community are weakly interconnected._
- **Are the 18 inferred relationships involving `code()` (e.g. with `case_colliding_files_refused()` and `cli_usage_errors()`) actually correct?**
  _`code()` has 18 INFERRED edges - model-reasoned connections that need verification._
- **Should `sign.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.07918367346938776 - nodes in this community are weakly interconnected._
- **Are the 5 inferred relationships involving `infer()` (e.g. with `evidence()` and `pipe_and_download_variants_are_critical()`) actually correct?**
  _`infer()` has 5 INFERRED edges - model-reasoned connections that need verification._