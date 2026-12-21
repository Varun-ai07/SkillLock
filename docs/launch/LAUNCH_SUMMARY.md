# SkillLock v0.3.0 — launch summary (one page)

**Status: ready to publish on your word. Nothing has been published,
pushed, or posted.** The repo is local-only (no remotes), version
0.3.0, Apache-2.0, 86 tests passing, README rebuilt as an honest
advertisement, release/CI workflows written and YAML-validated.

## What's in the launch kit (`docs/launch/`)

- `LAUNCH_CHECKLIST.md` — exact publishing sequence, each step tagged
  [YOU] / [MUSE] / [EITHER], incl. security settings, first-CI proof,
  tag/release, crates.io, Homebrew, rollback notes.
- `REPO_METADATA.md` — repo name recommendation, 3 description options
  (recommended marked), 20 topics with justifications, social preview
  and settings guidance.
- `social-preview.png` — 1280×640 vault-brand image, ready to upload
  (generator script included for reproducibility).
- `RELEASE_NOTES_v0.3.0.md` — GitHub release body with real demo
  transcript, install routes, evidence, honest limitations, assets.
- `ANNOUNCEMENTS.md` — Show HN, X thread, LinkedIn, Reddit (with
  removal-risk warnings), Product Hunt, dev.to/Hashnode outline.
  Note: HN/Reddit/dev.to restrict LLM-written copy — rewrite by hand.
- This summary.

## Verified locally for real (this pass)

- Full test suite: **86 pass**; `cargo fmt --check` clean; clippy
  `-D warnings` clean; demo exit 0; dogfood verify/audit exit 0.
- `cargo publish --dry-run` **passes** (37 files, 70.5 KiB compressed
  after adding a crate `exclude` list; only warning is the expected
  missing `repository`/`homepage`, filled at publish time).
- Install script exercised against local artifacts: placeholder repo
  refused, checksum-verified install works, checksum mismatch refused.
- Workflow YAML parses; internal links/anchors/images across README,
  docs, and launch kit all resolve; clean-room tarball extract works.

## The 5 decisions/actions only you can make

1. **GitHub owner + repo name** (recommended repo name: `skilllock`).
2. **Public now, or private first** for one CI shakedown (recommended:
   private → green CI → flip public).
3. **crates.io at launch or GitHub-only first** (recommended:
   GitHub first; name isn't reserved until published).
4. **Announcement channels/order** (recommended: GitHub → Show HN →
   X → LinkedIn → article; Product Hunt later).
5. **Domain/website** for the landing page, or README-only for now
   (recommended: README-only until hosted).

Plus account actions only you can do: create the repo, `cargo login`
token if publishing to crates.io, posting announcements.

## Sequence once you say go

Create repo → fill `OWNER` placeholders + Cargo `repository` → push →
description/topics/social preview → security settings → first CI run
(the macOS/Windows proof) → tag `v0.3.0` → release workflow builds
4 binaries + checksums + SBOM → verify downloaded assets → paste
release notes → optional crates.io publish → fresh-clone quickstart
verification → announce.

## Risks, plainly

- **Name collisions — real and current:** crates.io API returned 404 for `skilllock`, `skill-lock`, and
  `skilllock-cli` on 2026-12-21 (point-in-time, not a reservation), but the name space is crowded:
  `techdevfun/skill-lock` and `@mpkk/skill-lock` (npm) pin skills by
  hash, `skills-lock/skil-lock` pins a capability surface,
  `luisalima/skills-lock` is a skills package manager, and ContextLock
  does publisher signing. None is this project, but search confusion
  is likely; differentiation (signed lockfile + permission audit +
  revocation, Rust single binary) must lead every announcement, and
  the crates.io/GitHub names should be claimed promptly once decided —
  availability is not reserved until published.
- **Private-first caveat:** on GitHub Free, branch protection,
  secret scanning, and CodeQL are public-repo features; staging
  privately means those unlock only when flipped public (Dependabot
  works either way). `.github/dependabot.yml` is already committed.
- **First CI run unknowns:** macOS/Windows have compile-checked
  locally but never executed; first GitHub run is the proof and may
  surface platform bugs (paths, key permissions, test assumptions).
- **Release workflow unrun:** YAML-validated, actions SHA-pinned, but
  asset naming/checksum/SBOM steps prove out only on the first tag.
- **Pre-1.0 honesty:** no registry/PKI yet, heuristic permission
  audit; announcements must not overclaim (drafts already don't).
