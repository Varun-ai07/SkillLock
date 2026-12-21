# SkillLock v0.3.0 — launch checklist

Publishing is a one-step decision; this is the exact sequence once the
decision is made. **Nothing in this kit has been published.** Steps are
tagged:

- **[YOU]** — only the account owner can do/authorise this.
- **[MUSE]** — Muse can do this once authorised, in the open, with
  evidence reported back.
- **[EITHER]** — whoever is at the keyboard.

## 0. Decisions needed first (5)

1. **[YOU]** GitHub owner (personal username or org) and repo name
   (recommended: `skilllock`; see `REPO_METADATA.md`).
2. **[YOU]** Public immediately, or private first for a CI shakedown
   (recommended: private for one CI run, then flip public — same repo,
   no re-push; note Actions minutes/branch-protection features differ
   by plan for private repos).
3. **[YOU]** Publish to crates.io at launch, or GitHub-only first
   (recommended: GitHub first, crates.io after first green CI +
   release; crate name availability is not reserved until published).
4. **[YOU]** Announcement channels and order (recommended: GitHub →
   Show HN → X thread → LinkedIn → dev.to/Hashnode article → Product
   Hunt later; r/rust weekly thread only; skip r/programming launch
   post). Rewrite drafts by hand where venue rules require it
   (`ANNOUNCEMENTS.md`).
5. **[YOU]** Domain/website for the landing page, or README-only for
   now (recommended: README-only; add website field when hosted).

## 1. Pre-flight (local, before any push)

- [ ] **[MUSE]** Working tree clean, full test suite + fmt + clippy +
  demo + dogfood verify/audit green (re-run at launch, record output).
- [ ] **[MUSE]** Placeholder sweep clean except the known list in §9;
  fill `OWNER` values once the repo path is known:
  `sed -i 's|OWNER/skilllock|<owner>/skilllock|g' packaging/install.sh packaging/skilllock.rb`
  then re-run install-script local test.
- [ ] **[MUSE]** Add to `Cargo.toml` once repo exists:
  `repository = "https://github.com/<owner>/skilllock"` and
  `homepage = "https://github.com/<owner>/skilllock"` (or landing URL);
  commit; re-run `cargo publish --dry-run`.
- [ ] **[YOU]** Confirm no secrets in history: `git log -p | grep -iE
  'token|secret|password|BEGIN.*PRIVATE'` reviewed; private signing
  keys were never committed (`skilllock.key` is gitignored).

## 2. Create the repository

- [ ] **[YOU]** Create repo `<owner>/skilllock` on GitHub (empty: no
  README/license/.gitignore — this repo already has them), public or
  private per decision 2.
- [ ] **[EITHER]** Push:
  ```sh
  cd skilllock
  git remote add origin git@github.com:<owner>/skilllock.git
  git branch -M main
  git push -u origin main
  ```
- [ ] **[EITHER]** Set description + topics + social preview from
  `REPO_METADATA.md` / `social-preview.png`
  (Settings → General; About gear icon for description/topics/website).

## 3. Repo settings and security features

- [ ] **[EITHER]** Settings → General: Issues on, Discussions on
  (add Q&A category), Wiki off, Projects off; squash merge on,
  auto-delete head branches on.
- [ ] **[EITHER]** Settings → Security: private vulnerability
  reporting on; Dependabot alerts + security updates on
  (`.github/dependabot.yml` already committed for cargo + Actions);
  secret scanning + push protection on; code scanning → CodeQL
  default setup; dependency review on PRs. Eligibility (researched
  2026-12-22): on GitHub Free these are free for **public** repos;
  private repos get Dependabot but branch protection, secret scanning
  and CodeQL need a paid plan — enable what's offered, re-check after
  flipping public.
- [ ] **[EITHER]** Settings → Actions: enabled; workflow permissions
  read/write only where release workflow needs `contents: write`
  (already scoped in YAML); fork PR approval required for first-time
  contributors.
- [ ] **[EITHER]** Branch protection for `main` after first green CI:
  require PR, require status checks (the `test` matrix jobs), require
  branches up to date, block force pushes/deletions. Approvals 0–1
  while solo.

## 4. First CI verification (the macOS/Windows proof)

- [ ] **[MUSE]** Watch the `skilllock` workflow on the pushed commit:
  fmt, clippy, test, release build, dogfood verify/audit across
  ubuntu/macos/windows. This is the first real macOS/Windows execution;
  treat any failure as a launch blocker, fix, re-push.
- [ ] **[MUSE]** If private-first: flip to public only after CI green
  (Settings → General → Danger Zone → Change visibility), then
  re-enable any security features that were plan-gated.

## 5. Tag and release v0.3.0

- [ ] **[EITHER]** Annotated tag with short notes, then push it — the
  `release` workflow builds linux/macos-arm64/macos-x86_64/windows
  assets, `SHA256SUMS.txt`, and the SBOM, and creates the release:
  ```sh
  git tag -a v0.3.0 -m "SkillLock v0.3.0 — package-lock for AI agent skills

  Pin AI agent skills by SHA-256, audit permissions, fail CI on silent
  change, revoke known-bad skills. See release notes."
  git push origin v0.3.0
  ```
- [ ] **[MUSE]** Verify the release workflow run: 4 binaries +
  `SHA256SUMS.txt` + SBOM attached; download each asset, recompute
  SHA-256, match against `SHA256SUMS.txt`; run the Linux binary
  (`--version`, demo) from the downloaded asset, not the local build.
- [ ] **[EITHER]** Replace the workflow's placeholder release notes with
  `RELEASE_NOTES_v0.3.0.md` (Releases → v0.3.0 → Edit), or pre-create
  the release with those notes before pushing the tag if you prefer
  notes-first (workflow uses `gh release create`; if the release
  already exists it will fail — so either let the workflow create it
  and edit after, or adjust the workflow to `gh release upload`).

## 6. crates.io (if decision 3 is yes)

- [ ] **[YOU]** crates.io account + API token (never paste the token
  into chat/repo; `cargo login` locally).
- [ ] **[MUSE]** `cargo publish --dry-run` green after `repository`
  is set (already verified locally pre-launch; see LAUNCH_SUMMARY).
- [ ] **[YOU/EITHER]** `cargo publish` — irreversible for that version;
  name is claimed on first publish. Then verify
  `cargo install skilllock` in a clean `CARGO_HOME` and run the
  quickstart with the installed binary.
- [ ] **[EITHER]** Add crates.io badge/link to README only after it
  resolves.

## 7. Homebrew tap (post-launch, optional)

- [ ] **[YOU]** Create `homebrew-tap` repo (or use an existing tap).
- [ ] **[MUSE]** Fill `packaging/skilllock.rb`: real owner, release
  URLs, and per-platform SHA-256 from the release `SHA256SUMS.txt`;
  `brew audit --strict` / `brew test` where Homebrew is available.
- [ ] **[EITHER]** Publish formula to the tap; verify
  `brew install <owner>/tap/skilllock` on a clean machine/CI runner.

## 8. Post-launch verification

- [ ] **[MUSE]** Fresh clone into a temp dir → README quickstart
  verbatim (install route a new user would take, audit/lock/verify/
  tamper/revoke) → record output.
- [ ] **[MUSE]** Install script end-to-end against the real release
  (`SKILLLOCK_REPO=<owner>/skilllock sh packaging/install.sh` in a
  clean HOME), checksum path exercised.
- [ ] **[EITHER]** Announce per decision 4, hand-rewritten where
  required; be present for comments; never ask for upvotes.
- [ ] **[EITHER]** Triage first issues; pin a "known limitations /
  roadmap" issue mirroring README honesty box.

## 9. Placeholder sweep (known list at kit creation)

Every placeholder that must be filled at publish time:

| Location | Placeholder | Fill with |
|---|---|---|
| `packaging/install.sh` | `OWNER/skilllock` default | `<owner>/skilllock` (or leave; users set `SKILLLOCK_REPO`) |
| `packaging/skilllock.rb` | `OWNER` ×4, `REPLACE_WITH_RELEASE_CHECKSUM` ×3 | owner; per-platform SHA-256 from release `SHA256SUMS.txt` |
| `Cargo.toml` | `repository`/`homepage` absent | GitHub URL once repo exists |
| `docs/launch/ANNOUNCEMENTS.md` | `<repo-url>` | published repo URL |
| README install routes | "once published" wording | update after crates.io/Homebrew go live |

Intentional non-placeholders: `evil.example.com` in examples/tests/
demo (fixture content, never executed), `OWNER` guard in install.sh
(refuses to run until set).

## 10. Rollback / unpublish notes

- **Bad release asset:** delete/replace the asset, publish a patch
  release; never silently swap a binary under the same version —
  checksums are the trust anchor.
- **Bad tag:** deleting a pushed tag + release is possible but anyone
  who fetched keeps it; prefer a fixed `v0.3.1`.
- **crates.io:** published versions cannot be deleted, only yanked
  (`cargo yank --version 0.3.0`); yanking blocks new installs, existing
  lockfiles keep working.
- **Repo visibility:** public → private is possible but forks/clones
  persist; assume anything pushed publicly is public forever.
- **Compromised signing key:** revoke affected lockfiles, rotate key,
  publish advisory via GitHub Security Advisories + release notes.
