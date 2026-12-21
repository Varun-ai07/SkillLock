# SkillLock — agent guidance

SkillLock is a signed lockfile for AI agent skills: `package-lock` for the
skills your coding agent loads. It pins exact skill contents by SHA-256,
shows the permissions a skill asks for, blocks silent changes, and can
revoke a poisoned skill everywhere. It is a security tool; correctness and
honesty about limitations matter more than features.

## Product spec (MVP)

- Discover skills: folders containing `SKILL.md` under `.opencode/skills/`,
  `.claude/skills/`, and `.agents/skills/` (project-relative, plus `--root`).
- Hash every file in a skill folder (SHA-256, hex) and derive one skill
  digest from the sorted `path:hash` list. Paths are normalised to `/`.
- Parse `SKILL.md` frontmatter: `name`, `description` (simple `key: value`
  lines between `---` fences; no full YAML dependency).
- Infer a permission manifest from skill content: shell commands, network
  URLs/hosts, filesystem paths, environment variables, MCP/tool mentions.
  Grade risk: `low` / `medium` / `high` / `critical` with reasons.
- Commands: `init`/`lock`, `verify`, `audit`, `update`, `revoke`, `list`,
  `keygen`, `sign`, `check-signature` (see README for exact UX).
  - `verify` exits non-zero on any silent change, missing/extra skill, or
    revoked hash, and prints a clear per-skill diff.
  - `update` re-pins only with an explicit `--yes` flag after showing diff.
  - `revoke <skill|hash>` records a revocation; verify then fails for it.
- Lockfile: `skilllock.lock`, JSON, deterministic key order, versioned
  (`"version": 1`). Optional Ed25519 signature sidecar `skilllock.lock.sig`
  with public key in `skilllock.pub`; private key never committed.
- Output: human-readable by default, `--json` for machines. Exit codes:
  0 ok, 1 verification/audit failure, 2 usage/IO error.
- Examples: `examples/` holds one clean skill and one poisoned skill used
  by the demo and tests. Never execute example skill content.

## Stack and architecture

- Rust (stable), single binary crate `skilllock`. Minimal dependencies:
  prefer std; approved crates: `sha2`, `serde`, `serde_json`, `ed25519-dalek`,
  `rand_core`/`getrandom` only if needed for keygen. No async runtime.
  No network access at runtime, ever. CLI parsing by hand (small surface).
- Modules: `src/main.rs` (CLI), `src/discover.rs`, `src/hash.rs`,
  `src/frontmatter.rs`, `src/permissions.rs`, `src/lockfile.rs`,
  `src/commands.rs`, `src/sign.rs`. Keep functions small and testable;
  core logic must not print — commands format output.
- Determinism: sorted paths/skills everywhere; lockfile bytes stable for
  identical input (except `generated_at`, which verify must ignore).

## Commands

```sh
cargo build            # build
cargo test             # full test suite (must pass before any commit)
cargo clippy -- -D warnings   # if clippy is available
cargo run -- --help    # CLI help
./scripts/demo.sh      # end-to-end demo: lock, tamper, verify fails, revoke
graphify update .      # refresh knowledge graph after code changes
```

Toolchain may live at `~/workspace/.tools/cargo/bin` in the build VM;
`export PATH="$HOME/workspace/.tools/cargo/bin:$PATH"` if `cargo` is absent.

## Conventions

- Test-first for core logic: write/extend tests in `tests/` (integration)
  or `#[cfg(test)]` (unit) before changing behaviour. Reproduce bugs with
  a failing test first.
- Least code that solves the problem; stdlib first; no new dependency
  without a one-line justification in BUILD_LOG.md.
- Errors: actionable messages naming the file/skill and the fix. No panics
  on user input; `unwrap` only where provably safe, with a comment.
- CLI UX and docs are design surfaces: precise language, aligned tables,
  no emoji spam, no marketing claims. Never claim a check that did not run.
- Security: treat all skill content as untrusted data. Never execute,
  source, or shell out to anything found in a skill. No secrets in repo,
  lockfile, logs, or prompts. Private keys are written `0600` and
  gitignored.
- Commits: small, one step per commit, message explains why. Local only;
  never push without explicit human instruction.

## Definition of done (per step)

1. Code compiles with no warnings; `cargo test` passes.
2. Behaviour demonstrated by a test or a recorded demo run.
3. README/BUILD_LOG updated if user-visible behaviour changed.
4. `graphify update .` run after structural code changes.

## Build log

`BUILD_LOG.md` records each build step: who/what produced it (human,
OpenCode model name), verification commands and results, decisions and
trade-offs. Keep it honest and current.

## graphify

This project has a knowledge graph at graphify-out/ with god nodes, community structure, and cross-file relationships.

When the user types `/graphify`, use the installed graphify skill or instructions before doing anything else.

Rules:
- When graphify-out/graph.json exists, use the graph before your first grep, search or source-file read for a codebase question, and put this rule in every subagent prompt that explores code. For a precise structural lookup, run a terse `file:line` command — `graphify def NAME`, `graphify callers NAME` / `graphify callees NAME` (add `--depth 3` for callers of callers), `graphify chain FROM TO`, `graphify importers FILE`, `graphify tests NAME`, or `graphify outline FILE`; `callers` already cross-checks with rg, so do not grep again to confirm. Use `graphify query "<question>"` for a broad question about how a feature spans files. Read raw files only for the lines these commands point to. Use `graphify path "<A>" "<B>"` for relationships and `graphify explain "<concept>"` for focused concepts. When the answer is under a Markdown heading, `graphify section "<heading>"` prints that section's text, so the .md need not be opened. These return a scoped subgraph, usually much smaller than GRAPH_REPORT.md or raw grep output.
- Dirty graphify-out/ files are expected after hooks or incremental updates; dirty graph files are not a reason to skip graphify. Only skip graphify if the task is about stale or incorrect graph output, or the user explicitly says not to use it.
- If graphify-out/wiki/index.md exists, use it for broad navigation instead of raw source browsing.
- Read graphify-out/GRAPH_REPORT.md only for broad architecture review or when query/path/explain do not surface enough context.
- After modifying code, run `graphify update .` to keep the graph current (AST-only, no API cost).
- A committed graphify-out/graph.json is rewritten whole on every build, so a large diff to it in a pull request is expected. Do not flag it as churn or suggest skipping the graph rebuild or its hooks.
