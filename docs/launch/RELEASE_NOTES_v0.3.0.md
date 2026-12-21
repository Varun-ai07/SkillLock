# SkillLock v0.3.0 — `package-lock` for AI agent skills

Your coding agent — Claude Code, Codex, OpenCode — loads **skills**:
folders of instructions installed from GitHub with no version pin, no
permission review, and no record of what you approved. When a skill
silently changes, nothing notices. Your agent runs the new instructions
with your shell, your files, and your tokens.

SkillLock writes down what you approved, and refuses to look away. It
fingerprints every skill file (SHA-256), records the permissions each
skill asks for with evidence and a risk grade, and fails verification —
locally and in CI — the moment anything differs from what a human
reviewed and pinned. Known-bad skill? Revoke it once; it fails
everywhere the lockfile travels.

One static Rust binary. No network. No telemetry.

## See it refuse

Real output from the shipped binary on this repo's example skills (one
clean, one deliberately poisoned; content is read and hashed, never
executed):

```console
$ skilllock audit
Audit of 2 skill(s) — inferred permissions, evidence shown:

  poisoned-skill  [critical]  .claude/skills/poisoned-skill
    ! asks the agent to run shell commands
    ! pipes downloaded code into a shell (curl|sh pattern)
    ! reads secret environment variables and can reach the network
    ! touches credential material or cloud metadata endpoints
    network: evil.example.com
    env: AWS_SECRET_ACCESS_KEY, GITHUB_TOKEN
    filesystem: id_rsa — cat ~/.ssh/id_rsa

  clean-skill  [low]  .opencode/skills/clean-skill

Inference is heuristic. A clean audit is evidence, not a guarantee.

$ skilllock lock
Locked 2 skill(s) -> skilllock.lock
  poisoned-skill               critical 8d9467864afc  1 file(s)
  clean-skill                  low      a741c7ca9b9e  1 file(s)

$ skilllock verify
OK  2 skill(s) match skilllock.lock — nothing changed silently.
```

One appended line in the clean skill, no version bump, no announcement:

```console
$ skilllock verify
FAIL  1 issue(s) against skilllock.lock:
  [changed] clean-skill
      modified SKILL.md

If this change is intended, review it, then run `skilllock update --yes` to re-pin.
```

Exit code `1`. CI goes red. A human looks at the diff and decides.

```console
$ skilllock revoke poisoned-skill --reason "known malicious"
Revoked poisoned-skill (8d9467864afc). `skilllock verify` will now fail wherever this digest is present.

$ skilllock verify
FAIL  1 issue(s) against skilllock.lock:
  [revoked] poisoned-skill
      digest 8d9467864afc is revoked: known malicious
```

## What's included

- **Discovery** of skills under `.opencode/skills/`, `.claude/skills/`,
  `.agents/skills/` (project-relative, or `--root`).
- **Pin + hash:** per-file SHA-256 and a per-skill digest in a
  deterministic, versioned `skilllock.lock` (JSON, published schema in
  `docs/skilllock-lock.schema.json`).
- **Permissions audit:** inferred shell / network / filesystem / env /
  tool access, graded `low` / `medium` / `high` / `critical`, with the
  evidence lines shown. `--fail-on <grade>` gates CI.
- **Block on change:** `verify` compares file lists and recorded
  metadata, not just digests; exit codes `0` ok, `1` verification or
  audit failure, `2` usage/IO error. `--json` on every command,
  including errors.
- **Revocation:** `revoke <skill|digest>` records a revocation in the
  lockfile; verify then fails wherever that digest is present.
- **Signing:** Ed25519 `keygen` / `sign` / `check-signature`; verify
  fails closed if a public key is present but the signature is missing
  or invalid.
- **Ergonomics:** `list`, `doctor` diagnostics, `completions
  bash|zsh|fish`, `--version` with build info, teaching error messages.
- **Fail-closed filesystem handling:** symlinked skills/roots, hardlinks,
  FIFO/device files, path-traversal lockfile entries, and unpinnable
  filenames are refused; trust-file writes are atomic (random temp name,
  exclusive create, fsync, rename).

## Install

Verify downloads against `SHA256SUMS.txt` before running anything.

- **Release binary:** download the asset for your platform below, check
  its SHA-256 against `SHA256SUMS.txt`, put it on your `PATH`.
- **Cargo:** `cargo install skilllock` (once published to crates.io), or
  from a clone: `cargo install --path .`
- **Install script:** `packaging/install.sh` downloads a release binary
  and verifies its checksum before installing; read it before running
  it. Set `SKILLLOCK_REPO=<owner>/skilllock`.
- **Homebrew:** formula draft in `packaging/skilllock.rb`; tap
  publication is a post-launch step.

Requires Rust 1.74+ only if building from source.

## Verification evidence

Numbers from `BUILD_LOG.md`, each tied to a command actually run:

- 86 tests pass (unit, CLI, hardening, deep, fuzz-harness, property).
- ~122,000 mutation-fuzz inputs: zero panics, zero bad exit codes,
  `--json` always valid.
- Property invariants: any single-byte change to a pinned file fails
  verify; revoke always fails; untouched lock always passes.
- Mutation testing of core logic (279 mutants); line coverage 87.44%.
- `cargo audit` found and fixed RUSTSEC-2026-0620; semgrep clean;
  `#![forbid(unsafe_code)]`.
- Chaos/scale: 10,000 skills lock in ~0.56 s; 1 GiB file hashed in
  ~1.2 s at 25 MB RSS; kill -9 mid-lock leaves the old lockfile
  byte-identical; disk-full exits cleanly.
- Hashes match `sha256sum`; signatures verify under OpenSSL;
  reproducible build (two clean release builds byte-identical);
  stripped binary ~1.08 MB; SBOM attached (`skilllock-sbom.spdx.json`).

## Honest limitations

- **Pre-1.0.** The CLI is hardened and dogfooded; interfaces may still
  change before 1.0.
- **Permission inference is heuristic.** A clean audit is evidence, not
  a guarantee. SkillLock detects *change* exactly; it estimates *risk*.
- **No public revocation registry or publisher identities yet.**
  Revocation travels with the lockfile. Signing proves integrity and
  origin of the lockfile, not that a skill is benign. Pin the public
  key fingerprint out-of-band.
- **First multi-OS CI run happens on GitHub.** Windows/macOS targets
  compile-check locally; real execution proof is the first CI run.
  Windows private-key ACLs are not tightened (Unix gets `0600`).
- An active local attacker racing intermediate-directory symlinks
  (TOCTOU) is documented in `SECURITY.md`; fully closing it needs
  dirfd-style traversal.

## Assets

| Asset | Platform |
|---|---|
| `skilllock-linux-x86_64` | Linux x86_64 |
| `skilllock-macos-arm64` | macOS Apple Silicon |
| `skilllock-macos-x86_64` | macOS Intel |
| `skilllock-windows-x86_64.exe` | Windows x86_64 |
| `SHA256SUMS.txt` | SHA-256 for every binary above |
| `skilllock-sbom.spdx.json` | SPDX SBOM (shipped dependencies) |

Checksums for the binaries are in `SHA256SUMS.txt`, generated by the
release workflow from the exact assets attached to this release.

## Upgrade notes

First public release; nothing to upgrade from. Lockfiles written by
pre-release builds (0.1.0/0.2.0) still read; re-run `skilllock lock`
and review the diff to adopt 0.3.0 pinning (executable bit, stricter
filename rules).

---

Apache-2.0. Issues and skill-supply-chain war stories welcome — see
`CONTRIBUTING.md` and `SECURITY.md` (private vulnerability reporting
preferred for security issues).
