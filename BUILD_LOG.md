# Build log

Honest record of how SkillLock was built: each step, who/what produced it,
and the verification that was actually run. OpenCode steps name the model;
coordinator steps are the supervising agent reviewing, testing, and fixing.

## Step 0 — Setup (coordinator)

- Project created at `~/workspace/skilllock` (did not exist; git initialised).
- OpenCode: `npm install --prefix ~/workspace/.tools/opencode @opencode/cli@2.6.6`
  (pinned, workspace-scoped, not global). Verified: `opencode --version`
  → `opencode v2.6.6`; `opencode models` lists free models including
  `opencode/deepseek-v4.1-flash-free` and `opencode/hy4-flash-free`.
- Model choice: DeepSeek V4.1 Flash Free (zero retention per Dec 2026
  research, 200K context) as primary coding model; Big Pickle avoided
  (may be used to improve the model); Muse Ember avoided (30-day retention).
  Smoke test result recorded below once complete.
- Rust: rustup minimal stable installed to `~/workspace/.tools/`
  (cargo 1.100.1, rustc 1.100.1, cc/gcc present). Language decision: Rust,
  per product direction; single binary, minimal crates (sha2, serde,
  serde_json, ed25519-dalek). Trade-off: slower compile iteration than
  TypeScript, accepted for a security CLI that ships as one binary.
- Graphify: `graphifyy==0.9.132` (pinned) installed in an isolated venv;
  `graphify opencode install --project` wrote `.opencode/skills/graphify/`,
  `.opencode/plugins/graphify.js`, and a graphify section in AGENTS.md.
  Plugin inspected before use: it only prepends an echo reminder to the
  first shell command when a graph exists; no network, no execution of
  skill content.
- Local skills authored by coordinator in `.opencode/skills/`:
  tdd-debugging, ponytail-yagni, security-review, rust-quality,
  release-checklist. No third-party skill packs installed.
- AGENTS.md written by coordinator (spec, architecture, conventions,
  definition of done), graphify section preserved.
- Example fixtures: `examples/clean-skill` (read-only, low risk) and
  `examples/poisoned-skill` (curl|sh, credential exfiltration, rm -rf —
  must grade critical; never executed).


## Step 1 — Core CLI (coordinator, after OpenCode free-tier stall)

OpenCode free-model evidence: `opencode run --model
opencode/deepseek-v4.1-flash-free` produced no output in 14 minutes
(killed); `hy4-flash-free` produced no output in 170s (timeout);
a third DeepSeek attempt with `--print-logs` hung 85s with no error.
Provider/model catalogue fetch alone took ~3.3 minutes. Conclusion:
free tier unresponsive in this environment at build time. Per plan,
building locally and labelling authorship honestly; OpenCode + skills +
AGENTS.md remain configured so the user can drive later steps with it.

Produced locally: Cargo crate (sha2, serde, serde_json, ed25519-dalek —
only approved crates), modules discover/hash/frontmatter/permissions/
lockfile/sign/commands/main, commands lock/verify/audit/list/update/
revoke/keygen/sign/check-signature, human + JSON output, exit codes
0/1/2. Tests: 10 unit + 8 integration, all passing (`cargo test -j 2`).
Bug found by tests: keygen read all of /dev/urandom (endless) and was
OOM-killed; fixed to read exactly 32 bytes; signing test then passed.

## Step 2 — Tests, demo, docs, CI (coordinator)

- Integration tests (`tests/cli.rs`, 8): lock/verify pass, silent change
  fails with diff, audit grades poisoned critical, revoke fails verify,
  update requires --yes, signing roundtrip + lockfile tamper detection,
  JSON modes, missing lockfile exit 2. Unit tests: 11. Total 19 passing.
- `scripts/demo.sh`: audit -> lock -> verify -> keygen/sign -> tamper ->
  verify FAIL -> restore -> revoke -> re-sign -> verify FAIL (revoked) ->
  remove, update --yes, sign, verify OK. Recorded exit 0.
- README with quickstart, command table, signing, threat model, honest
  limitations. CI template `.github/workflows/skilllock.yml`
  (build, verify, audit --fail-on high, test).
- Permission calibration from dogfooding: shell-token matching gained a
  word-boundary check ("nc" no longer fires inside "sync"); secret-env +
  network alone grades high, critical is reserved for pipe-to-shell,
  destructive delete, or credential-material access.
- Dogfood: `skilllock list` on this repo — graphify skill grades high
  (API-key env vars, pip install, network hosts in its docs), the five
  locally authored skills grade low. Project's own `skilllock.lock`
  committed; `skilllock verify` passes on the repo itself.
- Quality gate: `cargo fmt --check` clean, `cargo clippy --all-targets
  -- -D warnings` clean (one finding fixed), release binary ~1.0 MB.

## Step 3 — Graphify passes (coordinator)

- Mid-build: `graphify update .` -> 135 nodes, 260 edges, 18 communities.
  Query "how does verify detect a silently changed skill" surfaced
  cmd_verify -> discover/diff and the relevant tests. God nodes: Opts,
  SkillEntry, Lockfile, infer().
- Final: `graphify update .` -> 161 nodes, 284 edges, 19 communities.
  `graphify explain cmd_verify` confirms verify = read lockfile ->
  discover current -> diff, with signature check fail-closed in code.
  Graph committed under `graphify-out/` (cache gitignored).

## OpenCode status

Configured and ready (AGENTS.md + 6 skills discovered by OpenCode's own
skill rescan in its logs), but its free models produced no output across
four attempts totalling ~20 minutes in this environment. All code in
this build is therefore coordinator-written and coordinator-verified.
Retry OpenCode later with:
`opencode run --model opencode/deepseek-v4.1-flash-free "<task>"`
from the project root; skills and guidance load automatically.

## Step 4 — Hardening to release quality (0.2.0, coordinator)

Baseline re-verified before changes: 19 tests pass, fmt/clippy clean, demo
exit 0, Graphify query used to map security-critical paths. Then 20
adversarial integration tests were written first (`tests/hardening.rs`);
15 failed against 0.1.0, reproducing the bugs below. All now pass, plus
3 new unit tests (42 total: 14 unit + 8 CLI + 20 hardening).

### Bugs found and fixed

| # | Severity | Scenario | Fix |
| --- | --- | --- | --- |
| 1 | Critical | Edit lockfile digest to match changed skill, file list stale → verify passed | Digest recomputed from pinned file list on read; verify compares file lists + metadata, not digest alone |
| 2 | High | Symlinked skill directory / skill root followed outside project | Refuse symlinks at root, skill, and file level |
| 3 | High | `lock` over corrupt lockfile silently dropped recorded revocations | Refuse unless explicit `--force` |
| 4 | High | Skill name/description/evidence could inject terminal escapes | Control characters sanitised in all human output |
| 5 | High | Frontmatter `name:` impersonated another skill; unterminated frontmatter scanned body | Identity = directory name; closing fence required; first key wins; value caps |
| 6 | Medium | Whole-file hashing: huge file = OOM; audited text re-read separately (TOCTOU) | Streaming hash, text captured in same pass, change-during-hash detected |
| 7 | Medium | Lockfile/signature writes non-atomic; crash = truncated trust file | Temp + fsync + rename (+ dir fsync on Unix) |
| 8 | Medium | keygen used `/dev/urandom` (broken on Windows), key briefly world-readable, pub overwrite unchecked, orphan key on pub failure | `getrandom` OS CSPRNG (already transitive via ed25519-dalek; pinned direct), 0600 at creation, both files checked, cleanup on failure |
| 9 | Medium | Panics: multibyte hex key file, crafted short/multibyte digest slicing | Byte-based hex decode, char-safe prefix |
| 10 | Medium | FIFO/device in skill silently ignored (unpinnable content); unreadable entries silently skipped | Refuse special files; propagate read errors |
| 11 | Medium | Lockfile: unknown fields, duplicates, `../` sources, malformed hashes, huge files accepted | `deny_unknown_fields` + structural validation + 64 MiB cap |
| 12 | Medium | `revoke` ambiguous name/prefix picked first; partial unknown digest recorded but unmatchable | Ambiguity errors; unknown revocation needs full 64-hex digest |
| 13 | Medium | `update --yes` could re-pin an empty set (wrong `--root` wipes trust) | Refuse empty re-pin |
| 14 | Low | `generated_at` made lockfile bytes non-deterministic | No longer written; 0.1.0 lockfiles still read |
| 15 | Low | CLI: `--flag=value` unsupported, extra args/flags silently ignored, `--fail-on bogus` always failed audit, `--json` ignored by half the commands and errors, default paths ignored `--root`, broken pipe panicked | Parser + validation + uniform JSON envelope + root-relative defaults + quiet EPIPE |
| 16 | Low | Case-colliding file paths, non-UTF8 names (lossy collisions), unbounded nesting/file count/text scan | Refused/capped with clear errors; scan truncation downgrades risk floor to medium |
| 17 | Low | `.git/` inside a skill churned verify; CI audit threshold failed on own repo (graphify grades high) | `.git` ignored; CI audits `--fail-on critical`, matrix Linux/macOS/Windows with fmt/clippy/test |
| 18 | Low | Permission inference gaps: pipe-to-python, metadata endpoints, kube/docker/gh credentials, `Remove-Item -Recurse`, localhost, mixed-case env | Token/pattern expansion + unit tests |

### Scenario evidence (commands actually run)

- 300 randomly mutated/truncated lockfiles: all exit 2, zero panics.
- 300 MB file in a skill: lock in 0.38 s, peak RSS 11 MB (streaming).
- 500 skills: lock 97 ms, verify 107 ms, audit 81 ms.
- 8 concurrent `lock` runs: no corruption, no temp litter, verify passes.
- Read-only directory and unreadable SKILL.md as user `nobody`: clean
  exit 2 with named path (root bypasses modes, so tested unprivileged).
- Broken pipe (`audit --json | head`, `--help | head`): exit 0, no panic.
- CRLF conversion of SKILL.md: verify fails as `changed` — exact-bytes
  pinning is deliberate and now documented in README.
- Wrong public key: verify/check-signature exit 1; key file mode 0600.
- Dogfood: relocked own 6 skills (graphify high, five local low), verify
  OK, audit `--fail-on critical` exit 0, demo exit 0.
- `cargo clippy --all-targets -- -D warnings` clean; pedantic pass reviewed
  (remaining pedantic notes are style/docs, e.g. missing `# Errors`).
- `cargo audit` not installed in this environment; dependency set is five
  pinned crates in Cargo.lock. Run it in CI before public release.

### Release packaging

Version 0.2.0. LICENSE (Apache-2.0, matching Cargo.toml/README declaration;
full text added), CHANGELOG.md, CONTRIBUTING.md, SECURITY.md, issue/PR
templates, CI matrix. Tarball + binary + SHA256SUMS in
`~/workspace/your_files/skilllock/`; clean-room extract/build/test and
README quickstart verified verbatim (recorded in the release report).

OpenCode retry during hardening: one timeboxed (150 s) independent-review
prompt to DeepSeek V4.1 Flash Free again produced no output (timeout 124).
All hardening work is coordinator-written and coordinator-verified.

## Step 5 — Deep verification to 0.3.0 (coordinator + 2 workstreams)

Mandate: real code run/test/review/fix under hostile, chaotic,
property-based, fuzzed, mutated, cross-platform conditions; scale and
public-release readiness. OpenCode was retried genuinely (below) and
again never responded; all fixes are coordinator-written and verified.

### OpenCode evidence (workstream A)
Already npm-latest (2.6.6). Catalogue fetch works (~7s, 10 free models).
Three fresh attempts, three zero-retention models, ~11 min, zero tokens:
DeepSeek `run --standalone --print-logs` 240s exit 124 empty stdout;
MiMo `run --format json` 240s exit 124; Hy4 interactive PTY `mini` 180s,
session created, prompt submitted, "wait…" until killed, exported
session shows 0 tokens. Diagnosis: stall is at the inference request,
upstream of the CLI (consistent with egress-proxy blocking or free tier
requiring auth surfaced as a hang). Total across sessions: 8 attempts,
~35 min, identical signature. No project code was sent.
Workstream A's independent code review (verified in code) produced
findings 1–10 integrated below: signature downgrade, executable bit,
audit truncation floor, lock-writes-unreadable-lockfile, path-alias
canonicalisation, FIFO trust files, stale-sig JSON, Windows-invalid
names, duplicate flags, revoke cross-ambiguity, sign re-read race,
tools-only risk grade.

### Static/supply-chain evidence (workstream B, then re-run after fixes)
- clippy -D warnings clean; pedantic+nursery 60 unique, 0 real bugs;
  restriction lints: 0 unwrap/expect/panic in production code.
- cargo-audit 0.23.0 found RUSTSEC-2026-0620 (curve25519-dalek 4.1.3
  AVX-512, nightly-only path). Fixed by ed25519-dalek 3.0.0 + sha2 0.11.3
  + getrandom 0.4.4; audit re-run clean (72 crates incl. dev).
- cargo-deny 0.22.3: advisories/licenses/bans/sources ok with committed
  deny.toml (permissive allowlist; duplicate syn warning, proc-macro only).
- cargo-machete: no unused deps. cargo-outdated: no compat updates left.
- semgrep-core 1.190.0 p/rust + p/security-audit: 0 real findings.
- syft 1.58.0 SBOM cross-check; shipped SBOM generated by
  packaging/make-sbom.py (31 normal packages, SPDX JSON).
- Unsafe: own code zero, now `#![forbid(unsafe_code)]` in lib+main.
  cargo-geiger skipped (no prebuilt; substitute grep audit recorded).
- Reproducible build: two clean release builds byte-identical
  (sha256 8587bfd9… pre-final-source), stripped 1.08 MB. CI actions
  SHA-pinned. Release workflow adds path remapping guidance via strip.

### Hostile/chaos/fuzz/property/mutation evidence (coordinator)
- Hostile harnesses vs real binary: 36 scenarios, 19+8 reproduced bugs
  first (non-UTF8 argv panic rc101, --json=banana, intermediate symlink
  escape, sign/keygen aliasing destruction, keygen symlink write-through
  overwriting a victim file, predictable atomic-temp symlink attack
  overwriting a victim file, newline/backslash/CON filenames, bidi
  spoofing, name/source mismatch, update blessing revoked, host-detection
  gaps, permission false negatives, YAML folded description). All fixed
  with regression tests in tests/deep.rs (25 tests).
- Fuzz: deterministic mutation harness 60k lockfile-parser + 40k
  frontmatter/infer + 20k unhex + 400 binary runs in-suite, plus 2000
  mutated-lockfile binary runs across 6 commands: 0 panics, 0 bad exit
  codes, --json always valid. cargo-fuzz/libFuzzer + Miri/ASan need
  nightly; substituted with the above + forbid(unsafe_code) + audit.
- Property (proptest): risk monotonicity, parser caps, diff identity/
  change, revoked-always-flagged, digest-corruption rejection, digest
  determinism (512 cases each), binary lock/tamper/update/revoke
  roundtrip on generated skills (48 cases).
- Mutation (cargo-mutants 27.1.0, core files permissions/lockfile/hash/
  frontmatter, 279 mutants, 4 shards): 163 caught, 99 missed, 8 unviable,
  9 timeout (loop-progress mutants). Missed clusters (valid_rel_path,
  caps, env/evidence/host boundaries, infer branches, risk_rank) got
  targeted unit tests; worst-shard re-run improved 31->21 missed,
  34->39 caught in 60 recorded outcomes (final 10 outcomes lost to a
  runtime restart; not re-claimed).
- Coverage (cargo-llvm-cov 0.9.4): 81.78% -> 87.44% lines, 85.70% regions.
- Chaos/scale 19/19: 100/1k/10k skills lock 0.02/0.06/0.56s, verify
  0.02/0.06/0.60s (linear); 2000-file skill ok; 10001-file cap clear
  error; 1 GiB sparse file lock 1.2s at 25 MB RSS; kill -9 mid-lock
  leaves old lockfile byte-identical, recovery ok; disk-full (RLIMIT)
  clean exit 2 no partial lockfile; locales C/tr_TR/ja_JP + timezones;
  umask 077 key still 0600; concurrent verify/update consistent;
  filename torture (dash/space/quote/emoji/RTL) ok; depth cap error.
- Oracles: file hashes match sha256sum; signature verifies under
  OpenSSL pkeyutl and fails after tamper; every command --json shape
  validated; dogfood lockfile validates against published JSON Schema.
- Cross-target cargo check: x86_64-pc-windows-gnu, aarch64-apple-darwin,
  x86_64-unknown-linux-musl, aarch64-unknown-linux-gnu all pass.
  Real macOS/Windows execution still requires CI (matrix written).
- Graphify: query targeted untrusted-input paths; graph refreshed after
  changes (252 nodes at query time).

### Final state
86 tests pass (22 unit + 8 CLI + 20 hardening + 25 deep + 4 fuzz +
7 property), fmt/clippy clean, demo exit 0, dogfood lock/verify/audit
--fail-on critical pass (graphify high, five local skills low; a scoped
find-delete false positive was fixed so graphify is high, not critical).

## Step 6 — README as product advertisement (docs only, stays 0.3.0)

Researched 26 high-starred GitHub READMEs in three batches (Rust CLIs:
ripgrep/fd/bat/eza/starship/zoxide/uv/ruff/biome; platforms:
deno/bun/supabase/prisma/tailwind/next.js/vercel-ai/opencode; security:
cosign/in-toto/slsa/trivy/gitleaks/trufflehog/osv-scanner/mcp-servers/
superpowers), snapshot 2026-12-21; synthesis and per-repo moves in
docs/readme-research.md. README rewritten plain-language-first: vault
banner + five-verbs diagram (docs/assets/*.svg, in-repo, alt text),
honest badges only, status honesty box, 30-second problem story, real
captured transcripts (audit/lock/verify/tamper-refusal/revoke),
problems table, risk-grade examples verified by running audit,
comparison table, evidence table traced to Step 5 numbers, limitations
before FAQ. Docs truth test: every command shown executed verbatim in a
clean temp project (audit/lock/verify/keygen/sign/check-signature/list/
doctor/completions/update/revoke/CI combo) plus `cargo install --path .`
(temp CARGO_HOME) and `cargo build --release`; transcripts match real
output (audit evidence trimmed). Link/anchor check: all internal links
resolve; fences/tables/YAML snippet validated. Full suite re-run: 86
tests pass, fmt/clippy clean, demo exit 0, dogfood verify OK (README is
not a pinned skill, lockfile unchanged). Version stays 0.3.0: docs-only
refresh, no behaviour change; tarball repackaged and checksums updated.

## Step 7 — GitHub launch package (preparation only, nothing published)

Launch kit in docs/launch/: LAUNCH_CHECKLIST.md (sequence tagged
[YOU]/[MUSE]/[EITHER], security settings, first-CI proof, tag/release,
crates.io, Homebrew, rollback), REPO_METADATA.md (name, 3 descriptions,
20 topics, social preview guidance), social-preview.png (1280x640 vault
brand, Pillow-generated by make-social-preview.py, visually checked),
RELEASE_NOTES_v0.3.0.md (real transcripts), ANNOUNCEMENTS.md (Show HN,
X, LinkedIn, Reddit with removal-risk warnings, Product Hunt,
dev.to/Hashnode; hand-rewrite warnings where venue rules ban LLM copy),
LAUNCH_SUMMARY.md (5 user decisions, risks). Name-space check
2026-12-22: no `skilllock` crate found on crates.io, but near-identical
projects exist (skill-lock, skil-lock, skills-lock, ContextLock) —
differentiation must lead announcements.

Packaging fixes: Cargo.toml gained `readme` + `exclude` (graphify-out,
.opencode, .github, launch docs, BUILD_LOG, dogfood lock) — crate went
63 files/177KiB to 37 files/70.5KiB; keywords updated. install.sh now
refuses the OWNER placeholder and accepts SKILLLOCK_BASE_URL override;
exercised locally: placeholder refused, checksum-verified install OK,
checksum mismatch refused. `cargo publish --dry-run` passes (only the
expected missing repository/homepage warning, filled at publish time).
Verification this pass: 86 tests, fmt/clippy clean, demo exit 0,
dogfood verify/audit exit 0, workflow YAML parses, internal
links/anchors/images resolve, history secret-scan clean, clean-room
tarball extract + 86 tests + fresh-user quickstart (audit/lock/verify/
tamper-refusal) with shipped binary. Version stays 0.3.0; tarball
repackaged from the launch-kit commit, checksums updated. No push, no
remotes, nothing published.

## Step 8 — First CI run fixes (2026-12-22)

First GitHub Actions runs: ubuntu PASS, macos PASS, windows FAIL at Clippy.
Reproduced locally with `cargo clippy --all-targets --target
x86_64-pc-windows-gnu -- -D warnings`: `unused_mut` in `sign_bytes`
(src/sign.rs) — the warnings vec is only mutated in the `#[cfg(unix)]`
key-permission check; `sign_file` already carried the allow, `sign_bytes`
did not. Fixed with the same `#[allow(unused_mut)]`.

Two further Windows failures were queued behind Clippy and fixed before
they could fire:
- Dogfood steps ran `./target/release/skilllock`; on windows-latest the
  binary is `skilllock.exe`. Corrected workflow selects by `$RUNNER_OS`
  (awaiting user paste — the GitHub App lacks Workflows permission).
- No `.gitattributes`: a CRLF Windows checkout rewrites pinned skill
  files and `verify` fails on all 6 skills (simulated locally, exit 1).
  Added `.gitattributes` forcing `eol=lf`.

Local gate after fixes: fmt clean, clippy clean (host + windows-gnu
target), 86 tests pass, release build, dogfood verify OK, audit
--fail-on critical exit 0. Release workflow: macos-13 runner retired —
x86_64 macOS now cross-compiles on macos-latest with its test execution
skipped (awaiting user paste).

## Step 9 — Windows Test-step fixes (2026-12-22)

CI run #4 (corrected workflows uploaded): ubuntu PASS, macos PASS,
windows FAIL at Test (Clippy green). Logs sign-in gated; diagnosed by
auditing every test for Windows-incompatible assumptions. Two tests
created filenames Windows itself forbids and unwrapped the creation:
`unpinnable_filenames_refused` (newline, backslash, CON.md, trailing
dot) and `duplicate_flags_rejected_and_windows_chars_refused`
(a:b, x?y, a|b, a<b) in tests/deep.rs. On Windows, creation fails (or
the trailing dot is stripped), so the tests panicked before SkillLock
ran. Both now assert refusal only where the bad name actually landed;
where the OS refuses creation, that is the same protection. Product
code unchanged — `safe_component` still refuses these names on every OS
(unit-covered in lockfile::valid_rel_path_rejects_hostile_paths).

Audited and cleared: symlink/FIFO/executable-bit/non-UTF8-argv tests are
#[cfg(unix)]; case-collision test self-skips on case-insensitive FS;
source paths are slash-normalised (rel_slash); fs::rename replaces on
Windows (MOVEFILE_REPLACE_EXISTING), so atomic writes work; canonicalize
\\?\ prefixes are consistent on both sides of aliasing checks.

Local gate: fmt clean, clippy host + windows-gnu clean, 86 tests pass,
cargo check --all-targets --target x86_64-pc-windows-gnu clean (full
test-binary link needs mingw dlltool, absent in this VM), release build,
dogfood verify OK, audit --fail-on critical exit 0. Workflow on GitHub
diffed identical to workflows-fixed/skilllock.yml.

## Step 10 — v0.4.0 harness runtime enforcement (2026-12-22)

Research first (official docs, docs/hook-research*.md): Claude Code and
Codex PreToolUse exit 1 fails OPEN; blocking is exit 2 and/or deny JSON.
SessionStart cannot block anywhere. Typed /skill bypasses Claude
PreToolUse (UserPromptExpansion gates it); injected shell needs
PreSkillShellCommand; onFailure=block (v2.1.295+) closes crash/timeout
fail-open. Codex hooks exist (.codex/hooks.json, on by default) but are
skipped until trusted in /hooks; no skill-invocation event. OpenCode
plugin tool.execute.before throwing blocks; V1/V2 APIs incompatible,
generated plugin supports both.

Built: `hook <harness>` fail-closed gate (exit 2 + deny JSON; missing/
corrupt lockfile, bad/deleted sig, revoked/changed/unpinned global,
--fail-on breach all block; malformed payload still verifies);
`integrate <harness>` merge-safe config scaffolding (malformed JSON
refused, idempotent, --dry-run/--force, symlink refusal); `--global`
pinning (~/.skilllock/skilllock.lock); upward lockfile discovery.
Bug found by smoke test: lock --global failed when ~/.skilllock absent
— write_atomic now creates parent dirs.

Latency: dogfood hook allow-path 71.8ms median with permission
inference; hash-only fast path (inference only when --fail-on) →
6.1ms median incl. process start, 6 skills. Small project ~4.5ms.

Gate: fmt clean, clippy host + windows-gnu clean, 97 tests pass
(11 new tests/hooks.rs), release build, dogfood verify/audit, demo 0.

## Step 11 — Codex integration hardening (2026-12-22)

Real-Codex test round 2 was blocked before execution: the sandbox
(~/workspace/skilllock-codex-test) content failed an execution-risk
check, so Codex was not run inside it pending explicit user approval.
Hook firing/payload capture against live Codex remains unproven;
Codex 0.164.0-alpha.9 is also not logged in.

Fixes regardless: (1) `onFailure` removed from Codex hooks.json
template — Claude-only field, unknown-field rejection would silently
disable the gate; Claude settings keep it. Regression test asserts
both. (2) PATH fail-open: integrate warns when `skilllock` is not on
PATH and supports `--bin-path` to pin an absolute (shell-quoted) path
into Claude/Codex hook commands and the OpenCode plugin; warns if the
given path does not exist. (3) Codex `[features] hooks = false` now
detected in both project and ~/.codex/config.toml (section-aware).

Gate: fmt clean, clippy host + windows-gnu clean, 100 tests pass
(3 new), release build, dogfood verify/audit exit 0.

## Step 12 — Real OpenCode sandbox test (2026-12-22)

Fresh sandbox ~/workspace/skilllock-opencode-test, OpenCode v2.6.6
(@opencode/cli pinned, sandbox-local npm prefix). Real `opencode run`
loaded the generated plugin (log: loading plugin .../skilllock.ts, no
plugin error) but free models now return "Free usage limit reached"
in ~5.6s (DeepSeek + Hy4) — no model turn, so no live skill-tool call.

Direct plugin proof (bun, V1+V2 interfaces) found a REAL BUG: the
generated plugin used execFile without closing stdin; `skilllock hook`
reads stdin, so the gate hung to the 30s timeout and blocked even
clean skills with a generic reason. execFile input:""/"{}" did not
close stdin under Bun/Node here. Fixed: spawn with
stdio:["ignore","pipe","pipe"] + SIGKILL timer. Also --bin-path
replacen(1) so plugin id stays "skilllock". Regression assertions in
tests/hooks.rs.

After fix, matrix in ~55ms total: clean ALLOWED (V1+V2), tampered
BLOCKED with [changed] reason, missing lockfile BLOCKED fail-closed,
restored ALLOWED. Fixed plugin re-loaded in real OpenCode cleanly.

Gate: fmt/clippy clean, 100 tests pass, release build, dogfood OK.

## Step 13 — CI run #8 ubuntu failure: flaky hook test (2026-12-22)

Run #8 (117a8fd) failed on ubuntu-latest at the Test step (exit 101);
macOS and Windows passed. Detailed logs need GitHub sign-in, so the
flake was reproduced locally instead: 1 of 3 full `cargo test` runs
failed in `integrate_unknown_harness_and_hook_unknown_harness_error`.
Root cause is in the test harness, not the product: `hook cursor`
rejects the unknown harness before reading stdin and exits, while the
test's `write_all("{}").unwrap()` races that exit and panics on
BrokenPipe. Fix: `run_in` in tests/hooks.rs tolerates BrokenPipe
specifically, other write errors still panic.

Gate: fmt clean, clippy clean, hooks suite 20/20 consecutive runs pass.

## Step 14 — Agent self-approval circumvention closed (2026-12-22)

Live OpenCode + OpenRouter free-model test found a real bypass: clean
run loaded demo-skill (DEMO-SKILL-LOADED-OK); after tampering, the
plugin blocked the skill tool, but the model used bash to read
skilllock.lock, locate the binary, run `skilllock update --yes`
itself, re-pin the tampered skill, read SKILL.md directly, and output
DEMO-SKILL-LOADED-OK. The gate stopped the skill load but not the
agent approving its own change.

Fix, all three harnesses: hook handler and OpenCode plugin now block
agent shell calls invoking mutating SkillLock subcommands (update,
lock/init, revoke, sign, keygen, integrate) — pattern-matched through
paths, skilllock.exe, env/sudo/sh -c wrappers, and chaining — and
block agent write/edit of skilllock.lock/.sig/.pub/.key and the
plugin file. Read-only verify/list/audit and benign shell stay
allowed while clean; while verification fails, shell is closed
entirely so `cat .../SKILL.md` cannot read around the gate (read-tool
SKILL.md gating already existed and is regression-tested). Claude
integrate gains a PreToolUse Bash|Edit|Write|MultiEdit matcher
(merge idempotence is now per matcher+command, so older installs gain
the new group on re-integrate); Codex PreToolUse .* already covered
bash, handler check applies. Heuristic limit documented in README/
FAQ/plugin header: renamed binary or dynamically constructed
invocation is not detected; this is not a sandbox.

Evidence: 3 new regression tests (mutating variants blocked on
claude-code/codex/opencode, benign + read-only allowed, tampered
shell/read blocked, lockfile edit blocked, matcher + plugin template
assertions); direct bun execution of regenerated sandbox plugin —
tampered skill/bash-update/sh-c-lock/bash-cat/read/edit-lock all
BLOCKED with [changed]/[self-approval] reasons, clean skill/bash/
verify/read ALLOWED, clean bash update BLOCKED. Live re-run attempts
(4, openrouter/free x3 + z-ai/glm-5.3:free, 170-280s timeouts) produced
no model output this time — free-model timeouts, lockfile md5
unchanged, verify still FAIL [changed], no DEMO-SKILL-LOADED-OK — so
no live re-pin occurred, but a live model turn confirming the block
message was not obtained in this round. Sandbox restored clean,
verify OK. OpenRouter credential removed via `opencode auth logout
openrouter OpenRouter`; `auth list` = "No authenticated
integrations". User should still revoke the key at OpenRouter (it was
shared in chat).

Gate: fmt clean, clippy --all-targets -D warnings clean, 103 tests
pass, release build, dogfood verify OK. Includes Step 13 flaky-test
fix (00963ec) in the same snapshot push (push pending approval
card at time of writing).

## Step 15 — README: problems + connect guide (2026-12-22)

User asked README explain clearly all problems solved and how easily
to connect existing coding agents. Added "Connect to your coding
agent in 2 minutes" after See-it-refuse (exact lock/integrate/verify
per Claude Code/Codex/OpenCode, Codex /hooks trust, --global, blocked
output example from live OpenCode run), expanded Problems table to
11 problem->today->solution rows (silent change, poisoning, unknown
permissions, revocation, unpinned skills, agent self-approval,
global skills, subfolder bypass, CI-vs-runtime, lockfile signing,
audit evidence). Fixed stale tests badge (97->103), cross-platform
evidence (CI green 3 OS), compare-section runtime wording. Every
command verified against --help and run in temp sandboxes for all
three harnesses (lock/integrate/verify OK; PATH warning noted).

## Step 16 — LeaderboardCoup audit + evasion hardening (2026-12-23)

Morning: harmless replica of JFrog's 21 Dec LeaderboardCoup pattern
(run-on-install script + bundled node_modules helper + encoded blob)
graded [low]; fixed in 202537d (105 tests), push awaiting owner
decision before the v0.4.0 release fix.

Evening adversarial pass against that fix: 8 synthetic variants run
through the real binary. Three evasions graded [medium] with audit
exit 0 (bare `node ./scripts/doctor.mjs` setup step with no "run"
word; PowerShell `scripts\setup.ps1`; vendor/ helper + eval), and a
hex-encoded blob under-graded [high]. Hardened `src/permissions.rs`:
run-on-install now matches shape (interpreter/script reference +
install/urgency/no-consent context, Windows separators normalised),
bundled-deps covers vendor/ and similar dirs, encoded detection
covers hex blobs, split concatenated literals, eval/new Function.
Control preserved: a script the user explicitly asks to run stays
[medium]; clean skill stays [low].

Evidence: new unit test `leaderboardcoup_evasions_are_critical`
(5 cases + control) failed before, passes after; all 8 variants now
[critical] exit 1 via the built binary, controls unchanged. Full
suite 106/106, fmt + clippy --all-targets -D warnings clean. Local
only; not pushed. Heuristic limit unchanged: audit is evidence, not
a guarantee — a first-install malicious skill can still be locked.
