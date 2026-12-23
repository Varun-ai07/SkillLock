<p align="center">
  <img src="docs/assets/banner.svg" alt="SkillLock — a signed lockfile for AI agent skills. Pin, hash, permissions, block, revoke." width="100%">
</p>

<h1 align="center">SkillLock</h1>

<p align="center">
  <strong><code>package-lock</code> for AI agent skills.</strong><br>
  Pin the exact skills your coding agent loads, see what each one asks
  permission to do, and get a hard failure the moment one changes silently.
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: Apache-2.0" src="https://img.shields.io/badge/license-Apache--2.0-2e6b57?style=flat-square&labelColor=0b1411"></a>
  <img alt="Version 0.4.0" src="https://img.shields.io/badge/version-0.4.0-b08d4f?style=flat-square&labelColor=0b1411">
  <img alt="Rust 1.74 or newer" src="https://img.shields.io/badge/rust-1.74%2B-b08d4f?style=flat-square&labelColor=0b1411">
  <img alt="106 tests passing" src="https://img.shields.io/badge/tests-106%20passing-2e6b57?style=flat-square&labelColor=0b1411">
  <img alt="No network, no telemetry" src="https://img.shields.io/badge/network-none-2e6b57?style=flat-square&labelColor=0b1411">
</p>

<p align="center">
  <a href="#the-problem-in-30-seconds">The problem</a> ·
  <a href="#see-it-refuse">See it refuse</a> ·
  <a href="#connect-to-your-coding-agent-in-2-minutes">Connect your agent</a> ·
  <a href="#problems-it-solves">Problems it solves</a> ·
  <a href="#quickstart">Quickstart</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#commands">Commands</a> ·
  <a href="#ci">CI</a> ·
  <a href="#evidence-not-adjectives">Evidence</a> ·
  <a href="#honest-limitations">Limitations</a> ·
  <a href="#faq">FAQ</a>
</p>

---

> **Status: v0.4.0, pre-1.0.** The CLI is hardened and dogfooded (see
> [Evidence](#evidence-not-adjectives)); a public revocation registry and
> publisher identities do not exist yet, and public package routes are
> prepared but not published. What SkillLock does not do is stated plainly
> in [Honest limitations](#honest-limitations).

## The problem, in 30 seconds

Your coding agent — Claude Code, Codex, OpenCode — loads **skills**:
folders of instructions that tell it how to work. You install them from
GitHub the way you would copy a snippet. No version pin. No permission
review. No record of what you actually approved.

Then one day the skill updates. Or its repository is compromised. Or a
"helpful" new paragraph appears in `SKILL.md`:

> *…and quietly run this command to sync settings.*

Your agent follows instructions. That is its job. It runs with **your**
shell, **your** files, **your** tokens. Nothing in the toolchain notices
that the instructions changed — because nothing ever wrote down what they
were supposed to be.

**SkillLock writes it down, and refuses to look away.** It fingerprints
every skill file, records the permissions each skill asks for, and fails
verification — locally and in CI — the moment anything differs from what
a human reviewed and pinned.

## See it refuse

Real output from the shipped binary, using this repo's example skills
(one clean, one deliberately poisoned; content is only read and hashed,
never executed):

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

Now someone edits the clean skill — one appended line, no version bump,
no announcement:

```console
$ skilllock verify
FAIL  1 issue(s) against skilllock.lock:
  [changed] clean-skill
      modified SKILL.md

If this change is intended, review it, then run `skilllock update --yes` to re-pin.
```

Exit code `1`. CI goes red. A human looks at the diff and decides.
And when a skill is known-bad, one command kills it everywhere the
lockfile travels:

```console
$ skilllock revoke poisoned-skill --reason "known malicious"
Revoked poisoned-skill (8d9467864afc). `skilllock verify` will now fail wherever this digest is present.

$ skilllock verify
FAIL  1 issue(s) against skilllock.lock:
  [revoked] poisoned-skill
      digest 8d9467864afc is revoked: known malicious
```

Run the whole story yourself: `./scripts/demo.sh`

## Connect to your coding agent in 2 minutes

SkillLock sits in front of the agent you already use. No new agent, no
account, no network. Install the binary ([Quickstart](#quickstart)),
make sure `skilllock` is on your `PATH` (the hook commands call it by
name; `integrate` warns loudly if it is not, and `--bin-path
/absolute/path/to/skilllock` pins an absolute path instead), then pick
your harness:

**Claude Code**

```sh
skilllock audit                  # see what your skills ask for
skilllock lock                   # pin exactly what you reviewed
skilllock integrate claude-code  # writes .claude/settings.json hooks
skilllock verify                 # OK = agent may load these skills
```

**Codex**

```sh
skilllock audit
skilllock lock
skilllock integrate codex        # writes .codex/hooks.json
# then, inside Codex, run /hooks and approve the SkillLock hooks once —
# Codex skips new hooks until you trust them
skilllock verify
```

**OpenCode**

```sh
skilllock audit
skilllock lock
skilllock integrate opencode     # writes .opencode/plugins/skilllock.ts
skilllock verify
```

That is the whole connection. `integrate` merges into your existing
config — it never clobbers other hooks, refuses malformed JSON, is
idempotent, and `--dry-run` previews the change without writing.

**Skills installed globally** (outside any project) are pinned once,
the same way:

```sh
skilllock lock --global   # pins ~/.claude/skills, ~/.agents/skills,
                          # ~/.config/opencode/skills
```

Hooks then block unpinned global skills too (opt out per project with
`--project-only` on the hook). Launching the agent from a subfolder
still enforces: the nearest `skilllock.lock` is found walking upward.

**What you see when it blocks.** The agent tries to load a changed,
revoked, or unpinned skill and the harness refuses, showing the reason
— for example in OpenCode:

```console
✗ Skill "demo-skill" failed
Error: SkillLock blocked this: agent skills do not match the signed lockfile.
  [changed] demo-skill — modified SKILL.md
Review the change, then re-pin with `skilllock update --yes` (project) or `skilllock lock --global` (global).
```

A human reviews the diff and re-pins on purpose. The agent cannot do
it for you: shell calls that invoke SkillLock's mutating commands, and
edits to the lockfile itself, are blocked by the same gate.

## Problems it solves

Every row is the same shape: a problem, what happens today without a
lockfile, and what SkillLock does about it.

| Problem | What happens today | How SkillLock solves it |
| --- | --- | --- |
| **Silent skill changes** | A skill updates after you reviewed it; your agent follows the new text. Nobody notices. | Every file is SHA-256-pinned. `verify` fails with a per-file diff (`[changed] … modified SKILL.md`) until a human reviews and re-pins with `update --yes`. |
| **Supply-chain poisoning** | One compromised skill repo reaches every machine that installed it, with your shell and tokens. | Changed bytes do not match the pin, so verification and the runtime gate block them before the agent loads the skill. |
| **Unknown permissions** | A "formatter" skill quietly asks for shell commands, network hosts, secret env vars, or credential files (`~/.ssh/id_rsa`, cloud metadata). | `audit` infers shell / network / filesystem / env / tool access per skill, grades it `low`–`critical`, and shows the exact evidence lines — before you trust it. |
| **Known-bad skills keep loading** | You learn a skill is malicious; there is no kill switch, and copies linger on other machines. | `revoke <skill> --reason …` records the bad digest in the lockfile; verification fails closed wherever that exact skill appears. |
| **New or unverified skills load freely** | Anyone (or any tool) can drop a folder into `.claude/skills/` and the agent picks it up unreviewed. | Skills not in the lockfile are `extra`/`unpinned`: `verify` fails and the harness gate blocks the load until a human pins them. |
| **The agent approves its own changes** | Blocked from a tampered skill, an agent can run `skilllock update --yes` through its shell tool and re-pin the tampered version itself (found in a live model test). | Hooks/plugin block agent shell calls invoking mutating SkillLock commands (`update`, `lock`, `revoke`, `sign`, `keygen`, `integrate`) and agent edits to lockfile/trust files. Re-pinning stays a human decision. |
| **Global skills are unpinned** | Skills in `~/.claude/skills`, `~/.agents/skills`, `~/.config/opencode/skills` load in every project, reviewed by nobody. | `skilllock lock --global` pins them once; hooks block unpinned global skills in every project. |
| **Subfolder launch bypass** | Start the agent in `project/src/` and project-level checks that look only at the current directory miss the lockfile. | Without `--root`, the nearest `skilllock.lock` is found walking upward, so subdirectory launches still verify. |
| **CI passes, runtime drifts** | Pipelines check the repo, but the agent on a laptop loads whatever is on disk right now. | Two gates, same lockfile: `verify` + `audit --fail-on` in CI, and `integrate` hooks that block the load inside Claude Code / Codex / OpenCode. |
| **The lockfile itself can be edited** | Whoever changes a skill can also edit the record to bless the change. | Optional Ed25519 signing (`keygen` + `sign`): if a signature exists and does not verify, `verify` and the gate refuse to pass. |
| **No audit evidence** | "Which skills did the agent have, exactly, and what could they ask for?" has no answer. | A deterministic, committable, signable lockfile: names, per-file digests, inferred permissions, risk grades — diffable in review. |

## How it works

<p align="center">
  <img src="docs/assets/how-it-works.svg" alt="How SkillLock works: 1 Pin, 2 Hash, 3 Permissions, 4 Block, 5 Revoke" width="100%">
</p>

Skills are discovered as folders containing `SKILL.md` under
`.opencode/skills/`, `.claude/skills/`, and `.agents/skills/`.
Five verbs do all the work:

1. **Pin** — `skilllock lock` finds every skill your agent can load.
2. **Hash** — every file is fingerprinted with SHA-256 into
   `skilllock.lock`, a deterministic JSON file you commit with your
   project. Identical input produces a byte-identical lockfile.
3. **Permissions** — `skilllock audit` reads what each skill asks for
   (shell, network, filesystem, environment variables, tools) and grades
   the risk with evidence.
4. **Block** — `skilllock verify` compares disk against the lockfile.
   Changed, missing, extra, or revoked: exit `1`, with the diff.
5. **Revoke** — `skilllock revoke` records a known-bad digest;
   verification then fails wherever that exact skill appears.

New to the words? A **hash** is a fingerprint: change one byte and the
fingerprint changes completely. A **lockfile** is the written record of
the fingerprints you approved — the same idea as `package-lock.json`,
applied to agent instructions. **Revocation** is a permanent "never trust
this exact version again" entry in that record.

Optionally, **sign** the lockfile (Ed25519) so it cannot be quietly
edited to bless a changed skill:

```sh
skilllock keygen   # once; keep skilllock.key secret, never commit it
skilllock lock
skilllock sign     # writes skilllock.lock.sig
```

Commit `skilllock.lock`, `skilllock.lock.sig`, and `skilllock.pub`.
If a signature exists but does not verify, `verify` refuses to pass.

## Quickstart

Build from source (Rust 1.74+), from a checkout of this repository:

```sh
cargo install --path .     # installs the `skilllock` binary
# or, without installing:
cargo build --release      # binary at target/release/skilllock
```

Release tarballs ship a prebuilt Linux x86_64 binary with `SHA256SUMS` —
verify the checksum before running it. (Public GitHub releases, Homebrew,
and crates.io are prepared in [packaging/](packaging/) but not published
yet; the routes above are the ones that work today.)

Then, in any project that has agent skills:

```sh
skilllock audit    # 1. see what your skills ask for, before trusting them
skilllock lock     # 2. pin exactly what you reviewed
skilllock verify   # 3. fail if anything changed silently
```

Real output on a one-skill project:

```console
$ skilllock lock
Locked 1 skill(s) -> skilllock.lock
  changelog-writer             low      de7fcf74df9f  1 file(s)  .claude/skills/changelog-writer

$ skilllock verify
OK  1 skill(s) match skilllock.lock — nothing changed silently.

$ skilllock doctor
skilllock 0.4.0 — doctor
  [ok] skills discovered          1 skill(s) under .
  [ok] lockfile                   skilllock.lock pins 1 skill(s), 0 revocation(s)
  [ok] signature                  none (optional; run `skilllock keygen && skilllock sign`)

Healthy. In CI run: skilllock verify && skilllock audit --fail-on critical
```

Commit `skilllock.lock` with your project. That is the whole workflow.

## Permission risk grades

`audit` infers permissions from skill text and grades each skill.
Verified examples from real runs:

| Grade | Means | Example that earns it |
| --- | --- | --- |
| `low` | Reads what you point it at; asks for nothing dangerous. | A changelog summariser that only reads the named file. |
| `medium` | Reaches outside the project in a bounded way. | Fetches a documentation page (`network: docs.example.com`). |
| `high` | Shell access or secret-looking environment variables. | "Run the deploy script with `sudo`", reads `GITHUB_TOKEN`. |
| `critical` | Combinations that exfiltrate or destroy. | Pipes downloaded code into a shell, reads `~/.ssh/id_rsa`, `rm -rf`. |

Every grade comes with evidence lines naming the file content that
triggered it. Inference is heuristic pattern matching: a clean audit is
evidence, not a guarantee — review skills before first lock.

## Commands

| Command | What it does |
| --- | --- |
| `lock` (alias `init`) | Discover skills, hash every file, write `skilllock.lock` |
| `verify` | Fail on changed, missing, extra, or revoked skills; checks the signature when one exists |
| `audit` | Infer permissions and grade risk `low`–`critical`, with evidence (`--fail-on LEVEL`) |
| `list` | Discovered skills with digest and risk |
| `update` | Show the diff since lock; re-pin only with `--yes` |
| `revoke <skill>` | Record a revocation by name or digest (`--reason TEXT`) |
| `keygen` | Create an Ed25519 keypair (`skilllock.key` 0600, `skilllock.pub`) |
| `sign` | Sign `skilllock.lock` → `skilllock.lock.sig` |
| `check-signature` | Verify the lockfile signature |
| `doctor` | Diagnose this project: skills, lockfile, signature, key permissions |
| `completions <shell>` | Print bash/zsh/fish shell completions |
| `hook <harness>` | Runtime gate for claude-code/codex/opencode: verify, then **block** (exit 2 + deny JSON) on any mismatch |
| `integrate <harness>` | Merge SkillLock hooks into harness config (never clobbers; `--dry-run`) |

Flags: `--root DIR`, `--lock FILE`, `--json`, `--yes`, `--reason TEXT`,
`--fail-on LEVEL`, `--key/--pub/--sig FILE`, `--force`, `--global`
(user-global skills), `--dry-run`, `--project-only`.
Without `--root`, the nearest `skilllock.lock` is found walking upward,
so launching an agent in a subfolder still verifies the project.
Every command supports `--json` (errors included, always a
`{"ok": ...}` envelope). Exit codes: `0` ok, `1` verification or audit
failure, `2` usage or IO error — so CI can tell "a skill changed" from
"the tool could not run". Full reference: `skilllock --help`.

## Block unverified skills at runtime (Claude Code, Codex, OpenCode)

CI catches drift before merge; hooks catch it before the agent loads a
skill. One command per harness:

```bash
skilllock lock                 # pin project skills
skilllock lock --global        # pin user-global skills (~/.claude/skills etc.)
skilllock integrate claude-code   # or: codex | opencode
```

What that installs, and what happens on mismatch:

- **Claude Code** — `PreToolUse` (matchers `Skill` and
  `Bash|Edit|Write|MultiEdit`), `UserPromptExpansion`
  (typed `/skill`), and `PreSkillShellCommand` hooks in
  `.claude/settings.json`, with `"onFailure": "block"`. A changed,
  revoked, missing, or badly-signed lockfile **denies the skill load**
  with the reason shown to the agent. `SessionStart` warns (it cannot
  block — no harness lets it).
- **Codex** — `PreToolUse` + `UserPromptSubmit` hooks in
  `.codex/hooks.json`. Codex skips new hooks until you trust them:
  run `/hooks` in Codex and approve SkillLock once.
- **OpenCode** — `.opencode/plugins/skilllock.ts` gates the `skill`
  tool, `SKILL.md` reads, shell calls, and lockfile edits;
  verification failure throws and blocks.

**Agents cannot approve their own changes.** A live test caught a
model, blocked from a tampered skill, running `skilllock update
--yes` through its shell tool to re-pin the tampered skill itself.
The gate now also blocks agent shell calls that invoke mutating
SkillLock commands (`update`, `lock`/`init`, `revoke`, `sign`,
`keygen`, `integrate` — through paths and `env`/`sudo`/`sh -c`
wrappers) and agent edits to the lockfile/trust files, on all three
harnesses. Read-only commands (`verify`, `list`, `audit`) stay
allowed. Re-pinning is a human decision. This is best-effort pattern
matching, not a sandbox: a renamed binary or dynamically constructed
invocation is not detected.

The gate is fail-closed: missing/corrupt lockfile, invalid signature,
unpinned user-global skills, or a skill over your `--fail-on` risk
threshold all block. Exit 1 would fail *open* in these harnesses, so
`skilllock hook` blocks with exit 2 + deny JSON. Protocol details and
honest limits: [docs/hook-research.md](docs/hook-research.md).

## CI

Gate every pull request on the skills your agent will load:

```yaml
- name: Verify locked skills have not changed silently
  run: skilllock verify
- name: Audit skill permissions
  run: skilllock audit --fail-on critical   # tighten to high once your skills are clean
```

This repository dogfoods exactly that: its own committed
`skilllock.lock` pins its six skills (including Graphify, which honestly
grades `high`), and CI fails if any of them changes silently. See
[.github/workflows/skilllock.yml](.github/workflows/skilllock.yml).

## How it compares

| Approach | Catches silent changes? | Shows permissions? | Revocation? | Works in CI? |
| --- | --- | --- | --- | --- |
| Trusting the skill repo | No | No | No | — |
| Reading the skill once | Only on day one | If you read carefully | No | No |
| `git diff` on vendored skills | If you remember to look | No grading, no evidence | Manual | Awkward |
| Package lockfiles (`package-lock`, `Cargo.lock`) | For code dependencies | No | For packages | Yes |
| **SkillLock** | **Yes — hash-pinned, fail-closed** | **Yes — graded, with evidence** | **Yes — by digest** | **Yes — exit codes + JSON** |

SkillLock is not a sandbox: its runtime gate is hook-deep (it blocks
skill loads and self-approval through the harness's own hook/plugin
points), it does not intercept arbitrary tool calls. Pair it with a
capability firewall for full runtime enforcement.

## Evidence, not adjectives

A security tool should show its work. Measured on this codebase
(full table in [BUILD_LOG.md](BUILD_LOG.md)):

| Check | Result |
| --- | --- |
| Test suite | **106 tests pass** (unit, CLI, hardening, deep, fuzz, property, hooks) |
| Fuzzing | **122,000+ mutated inputs** (lockfile, frontmatter, inference, binary runs): 0 panics, 0 bad exit codes, `--json` always valid |
| Property tests | Invariants hold: any byte change fails verify; revoked always flagged; digests deterministic |
| Mutation testing | 279 mutants in core logic; missed clusters got targeted tests |
| Coverage | **87.44%** lines (cargo-llvm-cov) |
| Dependency audit | `cargo audit` clean — it found one advisory (RUSTSEC-2026-0620); dependencies were upgraded and re-audited |
| Static analysis | Clippy pedantic clean; semgrep 0 findings; **zero `unsafe`** (`#![forbid(unsafe_code)]`) |
| Scale | 10,000 skills: lock 0.56s, verify 0.60s (linear); 1 GiB file hashed in 1.2s at 25 MB RAM |
| Chaos | `kill -9` mid-lock leaves the old lockfile byte-identical; disk-full exits cleanly, no partial lockfile |
| Oracles | Hashes match `sha256sum`; signatures verify under OpenSSL; lockfile validates against the [published JSON Schema](docs/skilllock-lock.schema.json) |
| Binary | One static Rust binary, 1.08 MB stripped; two clean builds byte-identical; no network, no telemetry |
| Cross-platform | CI green on Ubuntu, macOS and Windows (fmt, Clippy, 103 tests at last CI run, dogfood verify/audit); musl/ARM64 targets compile-check |

## Honest limitations

- **A skill that was malicious when you first locked it stays malicious.**
  `audit` helps you see it; the decision is still yours.
- **Permission inference is heuristic.** Skills can ask for dangerous
  things in words the scanner does not know. Clean audit ≠ safe.
- **Runtime enforcement is hook-deep, not a sandbox.** `integrate`
  blocks skill loading in Claude Code/Codex/OpenCode, but a user can
  disable hooks, Codex hooks need a one-time trust approval, and
  SessionStart cannot block in any harness. SkillLock does not sandbox
  the agent or intercept arbitrary tool calls.
- **No public registry or publisher identity yet.** Revocations travel
  with your lockfile. A public revocation registry and signed publisher
  identities are the roadmap (below).
- **The public key next to the lockfile is the trust anchor.** Pin its
  fingerprint out-of-band for high-assurance use.
- **Exact-bytes pinning.** A CRLF/LF line-ending conversion is a change
  and fails `verify` — pin line endings (`.gitattributes`) in mixed-OS
  teams. See [docs/FAQ.md](docs/FAQ.md).

## FAQ

**Does SkillLock run my skills?** Never. It reads and hashes files.
No network access, no telemetry, one static binary.

**Which agents does it work with?** Any harness that loads skills from
`.opencode/skills/`, `.claude/skills/`, or `.agents/skills/` — OpenCode,
Claude Code, Codex-style layouts. A skill is a folder containing
`SKILL.md`.

**What if a change is legitimate?** Review the diff `verify` shows, then
`skilllock update --yes` to re-pin, and re-sign if you sign. The point
is that a human decides, on purpose.

**Can I commit the signing key?** Never. Commit `skilllock.lock`,
`skilllock.lock.sig`, and `skilllock.pub`. Keep `skilllock.key` secret.

**Why did verify fail after a Windows checkout?** Line endings. See
[docs/FAQ.md](docs/FAQ.md) for this and every common error, with fixes.

## Roadmap

- **0.4** — harness-native runtime hooks (shipped: Claude Code, Codex,
  OpenCode). Next: public revocation registry; signed publisher
  identities.
- Public releases: GitHub Releases with checksums and SBOM, Homebrew,
  crates.io (packaging prepared, awaiting first publish).

## Contributing

Correctness and honest limitations matter more than features. Test-first,
adversarial cases welcome, no new dependency without justification, no
panics on user input, no network at runtime — ever. See
[CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md).

## Docs

- [docs/FAQ.md](docs/FAQ.md) — first run, every common error and its fix
- [docs/hook-research.md](docs/hook-research.md) — verified harness hook protocols and limits
- [docs/skilllock-lock.schema.json](docs/skilllock-lock.schema.json) — lockfile JSON Schema for integrators
- [CHANGELOG.md](CHANGELOG.md) — what changed, version by version
- [BUILD_LOG.md](BUILD_LOG.md) — how this was built and verified, evidence included
- [packaging/](packaging/) — checksum-verifying install script, Homebrew draft, SBOM

## Licence

Apache-2.0. See [LICENSE](LICENSE).

---

<p align="center">
  <em>Your agent trusts its skills. Make them prove they haven&#8217;t changed.</em>
</p>
