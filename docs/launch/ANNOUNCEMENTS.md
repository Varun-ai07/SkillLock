# SkillLock launch announcement drafts (v0.4.0)

> **Current launch pack:** the 5-platform sequence from the launch
> reels — Reddit r/SideProject, Hacker News Show HN, Product Hunt,
> Indie Hackers, Uneed — lives in
> `~/workspace/your_files/skilllock/launch-posts/` (schedule, rules
> checked 2026-12-23, one file per platform). Gate: fix the GitHub
> release first (tag is currently `0.0.0`, no binaries; `v0.4.0`
> tag + verified assets before any post). v0.4 story: runtime
> enforcement inside Claude Code/Codex/OpenCode + self-approval
> gate found in a live model test. 103 tests, CI green
> Ubuntu/macOS/Windows.

Honest-copy rules for every draft below: no invented users, stars,
testimonials, or benchmarks beyond `BUILD_LOG.md`; no "prevents attacks"
or "secures your agents" overclaims — SkillLock *detects silent change*
exactly and *estimates permission risk* heuristically; state pre-1.0 and
no registry yet; never ask for upvotes anywhere — ask people to try it
and give feedback.

> **Authorship warning (read first).** Hacker News bans LLM-generated
> **or LLM-edited** submission text and comments ("not even a tiny
> bit", guidelines + moderator note checked 2026-12-22) — the Show HN
> draft below is scaffolding only; hand-write every word and reply,
> and do not ask an LLM to polish your draft. Reddit sitewide allows
> AI content only with disclosure; r/programming, r/rust, and dev.to
> restrict or ban LLM-written launch copy. Product Hunt badges
> suspected AI comments "Likely AI". Rewrite in your own words and
> disclose AI assistance where the venue requires it.

Repo: https://github.com/Varun-ai07/SkillLock — verify each venue's current
rules the week you post; they changed repeatedly through 2026.

---

## Hacker News — Show HN

Link the GitHub repo (something people can run), not a landing page.
Title must start `Show HN:`, plain words, no hype, ~80 chars max.
Post the first comment immediately; be present to discuss.

**Title (recommended):**
`Show HN: SkillLock – a package-lock for AI agent skills`

Alternates:
- `Show HN: SkillLock, pin Claude Code skills by SHA-256 in CI`
- `Show HN: A Rust CLI that fails CI when an agent skill changes`

**First comment (scaffolding only — hand-write yours; add the v0.4
runtime gate + self-approval story, see launch pack file 02):**

> I kept installing skills for my coding agent from GitHub and realised
> nothing recorded what I'd actually approved. If a skill's SKILL.md
> changes tomorrow — update, compromise, or one "helpful" new paragraph
> — the agent just follows the new instructions with my shell and
> tokens.
>
> SkillLock is a lockfile for that. `skilllock lock` fingerprints every
> skill file (SHA-256) and records the permissions each skill asks for,
> graded low to critical with evidence lines. `skilllock verify` fails
> in CI the moment anything differs from what was pinned. `revoke`
> kills a known-bad digest everywhere the lockfile travels. Lockfiles
> can be Ed25519-signed; verify fails closed if the signature goes
> missing.
>
> One static Rust binary, no network, no telemetry. Pre-1.0: there's
> no public revocation registry or publisher identity yet, and the
> permission audit is heuristic — it estimates risk, it doesn't prove
> safety. Change detection is exact; risk grading is evidence.
>
> I'd especially like feedback on the permission inference: what would
> your skills grade, and is the evidence useful or noisy? https://github.com/Varun-ai07/SkillLock

---

## X / Twitter thread (6 posts)

Hook first, demo image/GIF in post 1, link last. 0–2 hashtags total.

1. Your AI coding agent follows instructions from skills you installed
   off GitHub. Nothing notices when those instructions silently change.
   I built the missing lockfile. [demo GIF: verify REFUSED]
2. The failure mode: a skill updates, or its repo is compromised, or
   one new paragraph appears in SKILL.md — "quietly run this to sync
   settings." Your agent obeys, with your shell, files, and tokens.
3. SkillLock pins every skill file by SHA-256 in `skilllock.lock` and
   records the permissions each skill asks for — graded low to
   critical, with the evidence lines shown.
4. `skilllock verify` in CI: one appended line in a skill → exit 1,
   `[changed] clean-skill`, build red. A human reviews the diff and
   decides. That's the whole point.
5. Known-bad skill? `skilllock revoke` once, and it fails everywhere
   the lockfile travels. Lockfiles can be Ed25519-signed; delete the
   signature and verify fails closed.
6. One static Rust binary, no network, no telemetry, Apache-2.0.
   Pre-1.0, no registry yet — audit grades are heuristic evidence, not
   a guarantee. Try it on your skills and tell me what it flags:
   https://github.com/Varun-ai07/SkillLock

---

## LinkedIn post

Hook in the first two lines (before the "see more" fold); personal
builder story, not a press release; 3–5 hashtags; end with a question.

> I install skills for my AI coding agent the way I used to copy
> snippets — from GitHub, unpinned, unreviewed.
>
> Then I asked a simple question: if one of those skills changed
> tomorrow, would anything notice? The answer was no. My agent would
> follow the new instructions with my shell, my files, and my tokens.
>
> So I built SkillLock: `package-lock` for AI agent skills. It
> fingerprints every skill file, shows the permissions each skill asks
> for (graded low to critical, with evidence), and fails CI the moment
> anything differs from what a human reviewed. A known-bad skill can be
> revoked once and fails everywhere.
>
> It's one static Rust binary — no network, no telemetry — and it's
> pre-1.0: no public registry yet, and the permission audit is
> heuristic evidence, not a guarantee. Change detection is exact;
> risk grading is a second pair of eyes.
>
> If your team uses Claude Code, Codex, or OpenCode skills: what would
> your current skills grade? https://github.com/Varun-ai07/SkillLock
>
> #AIAgents #SupplyChainSecurity #Rust #DevTools #OpenSource

---

## Reddit r/rust — caution, likely removal as a launch post

r/rust rule: applications that merely happen to be written in Rust are
off-topic; libraries/dev-tools *for Rust developers* are the exception,
and casual project posts belong in the weekly "What's Everyone Working
on this Week?" thread. SkillLock is a tool for agent-skill users, so:

- **Safe route:** post in the weekly thread with 2–3 sentences and the
  repo link, disclosing you're the author.
- **Full post only as a technical article:** what building a
  fail-closed security CLI in Rust taught you — e.g. symlink/TOCTOU
  attacks on atomic writes, predictable temp names, signature-downgrade
  fail-closed design, fuzzing a lockfile parser, `#![forbid(unsafe_code)]`
  in practice — with the product as the worked example, trade-offs vs
  alternatives, and why it matters to Rust developers. Bare link or
  README paste will be removed. Hand-write it; disclose authorship.

Weekly-thread draft (rewrite by hand):

> SkillLock — a signed lockfile for AI agent skills (Claude Code /
> Codex / OpenCode): SHA-256 pinning, permission audit with risk
> grades, CI verify that fails on silent change, revocation, and a
> runtime gate inside the harness. The interesting Rust parts were
> the hostile-filesystem cases: planted symlinks redirecting atomic
> writes, path aliasing destroying keys, signature downgrade.
> 103 tests, ~122k fuzz inputs. Pre-1.0, feedback welcome:
> https://github.com/Varun-ai07/SkillLock

## Reddit r/programming — no launch post; technical write-up only

Rule: no product promotion or "I made this" posts; no LLM-written
content. Only route: a deeply technical article where the write-up is
the focus — e.g. "Designing a lockfile that fails closed: digest
recomputation, revocation, and signature downgrade" — threat model,
attack cases reproduced against the binary, design decisions, honest
limits, one repo link at the end. Hand-written. If you don't want to
write that article, skip r/programming.

---

## Product Hunt

Name ≤40 chars; tagline ≤60; description ≤500; logo 240×240; gallery
1270×760 (use terminal screenshots of audit/verify REFUSED + social
preview); ≤3 tags; maker first comment pinned; never ask for upvotes.
CLI/OSS is eligible but secondary fit — expect positioning feedback.

- **Name:** SkillLock
- **Tagline:** `Package-lock for AI agent skills, blocked at runtime` (52 chars)
- **Description:** Your coding agent loads skills from GitHub with no
  pin and no permission review — and nothing notices when they change.
  SkillLock fingerprints every skill file (SHA-256), grades the
  permissions each skill asks for with evidence, fails CI on silent
  change, and blocks changed/revoked/unpinned skills inside Claude
  Code, Codex and OpenCode. It even blocks the agent re-pinning a
  tampered skill itself. One Rust binary, no network, no telemetry.
  (442/500 chars. Personal account, ~1-week new-account wait, launch
  12:01 AM Pacific; Thu/Fri better odds than crowded Tuesday in 2026
  data. Full plan: launch pack file 03.)
- **First comment (rewrite in your voice):** who you are, why you built
  it (unpinned skills, silent change, agent runs with your tokens),
  the three verbs that matter (pin, verify, revoke), who it's for
  (teams using Claude Code/Codex/OpenCode skills), honest limits
  (pre-1.0, no registry yet, heuristic audit), and one specific ask:
  "Run `skilllock audit` on your skills — what grade do they get, and
  is the evidence fair?"

---

## dev.to / Hashnode article outline

dev.to: use `#showdev`, max 4 tags, substantial original content (not a
link wrapper), disclose AI assistance, and note AI-assisted posts
should not primarily promote a product — hand-write a tutorial/build
story. Hashnode: technical posts welcome, no bulk/SEO/self-promo-only
posting, disclose and take responsibility for AI-assisted text.

**Working title:** "Your agent's skills can change silently. Here's a
lockfile that notices." (≤128 chars)

1. The problem, concretely: install a skill, watch it change, agent
   obeys. Threat model in one diagram.
2. What package managers solved that skills haven't: pin, hash,
   permissions, revocation — the lockfile analogy and where it breaks.
3. How SkillLock works: discovery, digest construction, permission
   inference with evidence, verify diff, revocation, signing — real
   commands and real output as text.
4. Attacks we reproduced against our own binary: digest-edit bypass,
   planted-symlink atomic-write redirect, signature downgrade,
   terminal-escape injection. What fixed each.
5. Verification beyond unit tests: fuzzing, property invariants,
   mutation testing, chaos runs — numbers with method.
6. Honest limitations and roadmap: heuristic audit, no registry/PKI
   yet, pattern-based self-approval gate, Codex `/hooks` trust step.
7. Try it: install, `audit` your skills, report grades/feedback.
   One repo link. Set canonical URL if cross-posting.

---

## Reddit r/SideProject — first feedback post

Self-promotion is the point of the sub; title format
`[SkillLock] - [short description]`. Reddit sitewide: disclose AI
drafting or hand-write; never ask votes; new accounts can be
spam-filtered, so comment genuinely first. Full post + timing:
launch pack file 01. Planned after release fix, Tue/Wed ~20:00 IST.

## Indie Hackers — lesson post + product page

New accounts must comment before posting (no published threshold);
create account early. Forum post is lesson-led, product name out of
the title ("My coding agent approved its own tampered skill…"),
link once, late; product page for permanence; update for Build
Board. $0/open-source stated plainly. Full draft: launch pack file 04.

## Uneed — blocked until own-domain landing page

Uneed rejects code-repository links and shared subdomains for the
free line; needs a landing page on its own domain. Free queue
≥50 days with score thresholds (<10 unpublished, ≥20 do-follow);
Skip the Waiting Line $39.99 picks a Tue–Thu date with permanent
do-follow. Do not submit the GitHub URL. Fields ready in launch
pack file 05 once the domain decision is made.
