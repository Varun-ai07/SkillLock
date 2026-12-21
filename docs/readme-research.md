# README research — what we borrowed and why

Snapshot: 2026-12-21 (UTC). Star counts are approximate snapshots from the
pages opened that day; they move daily and are recorded here only to show
the calibre of README studied, not as claims about those projects today.
26 repositories across three groups: Rust CLI tools, developer
platforms, and security / supply-chain / agent tools.

## Pattern synthesis — the moves that matter for SkillLock

1. **One-sentence replacement framing.** Winners name the incumbent or
   the workflow replaced (fd vs `find`, bat vs `cat`, uv vs pip+poetry).
   SkillLock: "`package-lock` for AI agent skills" — the analogy every
   developer already understands, stated in the first line.
2. **Proof above the fold, in the medium of the value.** Visual tools
   show screenshots; speed tools show benchmarks; a trust tool shows a
   refusal. Our hero proof is a real terminal transcript: audit flags a
   poisoned skill, verify blocks a silent edit, revoke kills it.
3. **Problem story before feature list.** A concrete 30-second scenario
   (skill silently changes → agent runs attacker instructions with your
   permissions) converts better than mechanism-first copy.
4. **Highlights as contrasts, not adjectives.** Problems table
   (today vs with SkillLock) and comparison table instead of
   "blazing-fast, military-grade" claims we cannot prove.
5. **Install: one honest path first.** The routes that work today
   (`cargo install --path .`, release binary + checksum) lead;
   unpublished routes (GitHub Releases, Homebrew, crates.io) are marked
   as prepared-not-published, never implied to exist.
6. **Quickstart = annotated transcript.** Three commands with real
   captured output, time-to-wow under a minute, full reference below.
7. **Numbers with method, or no numbers.** Evidence table ties every
   figure to BUILD_LOG.md (fuzz counts, coverage, scale timings,
   reproducible build). No benchmark without corpus and caveats.
8. **Honesty sections convert sceptics.** ripgrep's "Why shouldn't I
   use it?" pattern → our Honest limitations section, placed before the
   FAQ, not buried.
9. **Trust stack in order.** Few badges (license, version, Rust, tests,
   no-network — all verifiable), license, security policy, contributing
   rules. No fake stars/downloads/CI badges, no logo wall, no invented
   testimonials — we have no public users yet and say so by omission.
10. **README as router.** Deep material stays in docs/FAQ.md,
    SECURITY.md, CHANGELOG.md, BUILD_LOG.md; the README sells and
    orients, then links.
11. **Plain language first, jargon defined.** Hash, lockfile, and
    revocation each get a one-line definition for newcomers; depth
    follows for experts.
12. **Ownable visual identity, assets in-repo.** Vault banner/diagram
    SVGs (green-black, brass, jade, bone; vermilion only for REFUSED),
    captioned, alt-texted, small files — no stock gradients, no emoji
    icon soup.

## What we deliberately did not copy

- Sponsor blocks above the title; badge/flag soup.
- Unverifiable superlatives and multiplier claims without linked method.
- `curl | sh` as the only install path (ours verifies checksums, and
  says so).
- Install buried after a long tutorial; stale distro matrices.
- Star-history charts and testimonial walls a new project has not earned.
- Fear-mongering: the problem story is concrete and bounded, and the
  limitations section states exactly what SkillLock does not do.

## Repositories studied

### Rust CLI tools

| Repo | Approx. stars | README moves borrowed |
| --- | ---: | --- |
| BurntSushi/ripgrep | ~71k | Honest "why / why not", benchmarks with method and caveats, README as proof + router |
| sharkdp/fd | ~46k | Opinionated-defaults pitch, contrast-pair features, troubleshooting as FAQ |
| sharkdp/bat | ~62k | Banner + one-liner, feature-per-screenshot, name-clash warnings at install |
| eza-community/eza | ~24k | Demo in hero, single-binary framing (not: sponsor block above title) |
| starship/starship | ~61k | Product-landing hero, install in numbered steps (not: adjective bullets) |
| ajeetdsouza/zoxide | ~41k | Getting-started transcript before install, migration path |
| astral-sh/uv | ~94k | Tightest template: one-liner, replacement list, install immediately, timed transcripts |
| astral-sh/ruff | ~52k | Quantified claims with links, CI/editor snippets (not: testimonial wall we have not earned) |
| biomejs/biome | ~26k | Minimal friction install, playground trial, philosophy link |

### Developer platforms

| Repo | Approx. stars | README moves borrowed |
| --- | ---: | --- |
| denoland/deno | ~109k | Security shown in first program (`--allow-net`), not just asserted |
| oven-sh/bun | ~98k | Best anchoring one-liner ("drop-in Node.js replacement"); commands are the demo; platform caveats inline |
| supabase/supabase | ~116k | Known-anchor framing (Firebase), philosophy section, support triage by intent |
| prisma/orm (formerly prisma/prisma) | ~48k* | Maturity honesty: RC labelled, per-feature maturity levels, two-path quickstart with prerequisites |
| tailwindlabs/tailwindcss | ~99k | Cautionary: fame-dependent minimalism an unknown project cannot copy |
| vercel/next.js | ~144k* | Benefit-first framing; Good First Issues routing (not: social-proof-first hero we have not earned) |
| vercel/ai | ~29k | Benefit headline + mechanism proof; pre-empts the sharpest objection directly |
| anomalyco/opencode | ~235k | Screenshot as pitch; permission-based agent framing (build vs read-only plan); BETA honestly labelled |

\* Search-snapshot star counts; README content read via raw/preview pages.


### Security, supply-chain, and agent tools

| Repo | Approx. stars | README moves borrowed |
| --- | ---: | --- |
| sigstore/cosign | ~7k | Plain promise first; irreversible/privacy cost inside the quickstart; caveats and comparison FAQ with complementarity |
| in-toto/in-toto | ~1k | Role-based threat model; unusually direct honesty about default-allow traps |
| slsa-framework/slsa | ~2k | Incremental-adoption levels framing; draft vs released honesty |
| aquasecurity/trivy | ~41k | Two-list mental model (targets/scanners); quick start before theory; canary warning |
| gitleaks/gitleaks | ~32k (mirror) | Real finding output before install; status honesty at top; exit codes and bypass documented |
| trufflesecurity/trufflehog | ~30k | Pipeline mental model; expected output per recipe; copy-pasteable self-verification; CI gate-semantics trap spelled out |
| google/osv-scanner | ~12k | Calm non-fear framing; best data-sources/privacy section; countable coverage claims |
| modelcontextprotocol/servers | ~93k | Trust through scope refusal: honesty boxes at top, archived items separated |
| obra/superpowers | ~338k (mirror) | Methodology narrative, per-harness install with verification step, telemetry disclosure, "evidence over claims" |

Mirror rows: search returned no directly openable GitHub repo page, so
README content/stars come from mirrors reproducing the README.


## Sources

Pages opened 2026-12-21 (UTC). Rust CLI batch: github.com pages for
BurntSushi/ripgrep, sharkdp/fd, sharkdp/bat, eza-community/eza,
starship/starship, ajeetdsouza/zoxide, astral-sh/uv, astral-sh/ruff,
biomejs/biome. Platform batch: denoland/deno, oven-sh/bun,
supabase/supabase, raw prisma/orm README, tailwindlabs/tailwindcss,
Next.js README preview, vercel/ai, anomalyco/opencode. Security batch:
sigstore/cosign, raw in-toto README, slsa-framework/slsa,
aquasecurity/trivy, gitleaks mirror, trufflesecurity/trufflehog,
google/osv-scanner, modelcontextprotocol/servers, obra/superpowers
mirror. Star counts are snapshots from those pages, recorded for
calibre only.
