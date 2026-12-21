# Changelog

## 0.4.0 — harness runtime enforcement

- `skilllock hook <claude-code|codex|opencode>`: fail-closed runtime
  gate. Reads hook JSON on stdin, verifies project + user-global
  skills, blocks with exit 2 + deny JSON (exit 1 fails open in these
  harnesses — verified against official docs, docs/hook-research.md).
  Missing/corrupt lockfile, bad/deleted signature, revoked/changed/
  unpinned skills, and `--fail-on` threshold breaches all block.
  SessionStart warns via additionalContext (cannot block anywhere).
- `skilllock integrate <harness>`: merges hooks into
  `.claude/settings.json` / `.codex/hooks.json` or generates
  `.opencode/plugins/skilllock.ts` (V1+V2). Never clobbers existing
  hooks, refuses malformed JSON, idempotent, `--dry-run`/`--force`.
- `--global`: pin/verify user-global skills (~/.claude/skills,
  ~/.agents/skills, ~/.config/opencode/skills) in
  ~/.skilllock/skilllock.lock. Hooks block unpinned global skills
  unless `--project-only`.
- Upward lockfile discovery: without `--root`, the nearest
  skilllock.lock is found walking up from cwd (subdirectory launches).
- 11 new hook/integrate integration tests (97 total).

## 0.3.0 — deep-verification release

Verified far beyond unit tests: 120k mutation-fuzz iterations, property
invariants, mutation testing of core logic, chaos/scale runs (10k skills,
1 GiB file, kill -9, disk-full), cross-target checks (Windows/macOS/musl/
ARM), cargo-audit/deny/machete, semgrep, reproducible-build comparison.
Full evidence table in BUILD_LOG.md.

Security fixes reproduced against the real binary first:

- Non-UTF8 argv panicked (std::env::args); now a clean exit 2.
- Boolean flags accepted values (`--json=banana`), flag values swallowed
  following flags, `--help` ignored trailing garbage, flags belonging to
  other commands were silently ignored, duplicate flags last-won.
- Intermediate skill-root symlinks (`.opencode` -> outside) were followed.
- Trust-file path aliasing: `sign --sig skilllock.lock` overwrote the
  lockfile; `keygen --key x --pub x` destroyed the private key; lockfile
  inside a scanned skill could never verify. Aliasing now resolves
  symlinked parents and (on macOS/Windows) case.
- `keygen --force` wrote the private key through a planted symlink.
- Atomic-write temp name was predictable (`.skilllock.lock.tmp-<pid>`);
  a planted symlink there redirected the write. Temp files now use OS
  randomness + O_EXCL.
- Newline/backslash/Windows-invalid/reserved filenames were pinned
  (digest ambiguity, unrepresentable cross-OS); now refused.
- Bidi/format Unicode spoofing in output sanitised (not just controls).
- Lockfile skill name must match its source; manifest/description caps
  validated; `lock` never writes a lockfile its reader rejects
  (validate-on-write + inference caps).
- Signature downgrade fail-closed: public key present but signature
  deleted now fails verify. Executable bit pinned. Hardlinked skill
  files refused. FIFO trust files error instead of hanging.
- Audit scan truncation floors risk at high (payload past the cap).
  Host detection: uppercase schemes, userinfo, IPv6. Permission tokens:
  git clone, Invoke-RestMethod, certutil/bitsadmin pipes, credential
  files, destructive git/find variants, tab-evasion normalised.
- YAML folded/literal block descriptions parsed. `.git` file ignored.
  Nested skills warned. `update --yes` never blesses a revoked skill.
- Dependencies: ed25519-dalek 3, sha2 0.11, getrandom 0.4 — clears
  RUSTSEC-2026-0620 (curve25519-dalek AVX-512). `#![forbid(unsafe_code)]`.
  Release binaries stripped; CI actions SHA-pinned; deny.toml committed.

New: `doctor` diagnostics, `completions bash|zsh|fish`, `--version` build
info, docs/FAQ.md, published lockfile JSON Schema, release workflow
(tag -> multi-OS assets + SHA256SUMS + SBOM), checksum-verifying install
script and Homebrew draft in packaging/.

Breaking: flags are strictly per-command; duplicate flags rejected;
unpinnable filenames refused; executable bit pinned (pre-0.3 lockfiles
read with executable=false).

## 0.2.0 — hardening release

Security fixes found by adversarial testing (full table in BUILD_LOG.md):

- Lockfile digest is recomputed from the pinned file list on read; editing
  the digest alone can no longer bless changed content. `verify` compares
  file lists and recorded metadata, not just digests.
- Symlinked skill directories and skill roots are refused (previously only
  symlinked files inside a skill were). Special files (FIFO/device) are
  refused instead of silently ignored.
- `lock` refuses to overwrite an unreadable lockfile instead of silently
  dropping its revocations (`--force` discards explicitly).
- Terminal escape injection via skill name/description/evidence is
  sanitised in human output.
- Frontmatter identity: a skill's name is its directory name; a mismatched
  frontmatter `name:` can no longer impersonate another skill. Unterminated
  frontmatter is ignored.
- Hashing streams (constant memory, audited text is hashed text); lockfile
  and signature writes are atomic; keygen uses the OS CSPRNG on all
  platforms via `getrandom` (no `/dev/urandom` assumption) and creates the
  private key `0600` from the first byte.
- Lockfile bytes are deterministic (volatile `generated_at` no longer
  written; 0.1.0 lockfiles still read). Unknown fields, duplicate entries,
  path traversal, malformed hashes, and oversized lockfiles are rejected.
- CLI: `--flag=value`, `--` terminator, unknown/extra arguments rejected,
  `--fail-on` validated, `--json` on every command including errors,
  default paths resolve inside `--root`, broken pipe exits quietly.
- `revoke` refuses ambiguous names/prefixes and partial unknown digests.
- `update --yes` refuses to re-pin an empty skill set.
- Permission inference: pipe-to-interpreter variants, cloud metadata
  endpoints, more credential paths, destructive operations, localhost,
  mixed-case env vars.

Breaking: `--json` output is now a uniform `{"ok": ...}` envelope for all
commands. Skill identity is the directory name. `.git/` inside skills is
ignored.

## 0.1.0 — initial MVP

Discovery, SHA-256 lockfile, verify/block-on-change, permission audit,
revocation, Ed25519 signing, demo, CI template.
