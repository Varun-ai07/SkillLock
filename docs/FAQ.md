# SkillLock FAQ and troubleshooting

## First run

```sh
skilllock doctor     # check this project: skills, lockfile, signature, keys
skilllock lock       # pin the skills you have reviewed
skilllock audit      # see what each skill asks for, with evidence
skilllock verify     # in CI: fail if anything changed silently
```

`skilllock --help` lists every command. `skilllock completions bash|zsh|fish`
prints shell completions. Every command supports `--json`; exit codes are
`0` ok, `1` verification/audit failure, `2` usage or IO error, so CI can
distinguish "a skill changed" (1) from "the tool could not run" (2).

## Errors you may meet, and what to do

| Error | Meaning | Fix |
| --- | --- | --- |
| `no skills found under ...` | No folder with `SKILL.md` in `.opencode/skills`, `.claude/skills`, `.agents/skills` | Check `--root`; skills are folders, not files |
| `cannot read lockfile ... Run skilllock lock first` | No lockfile yet | `skilllock lock` after reviewing skills with `audit` |
| `FAIL [changed] <skill>` | A pinned file differs (modified/added/removed listed) | Review the diff; if intended, `skilllock update --yes` and re-sign |
| `FAIL [unlocked]` | A skill exists that is not pinned | Review it, then `update --yes`, or delete it |
| `FAIL [missing]` | A pinned skill vanished | Restore it, or `update --yes` to accept the removal |
| `FAIL [revoked]` | A revoked digest is present | Remove that skill; revocation is never re-pinned by `update` |
| `FAIL [lockfile-mismatch]` | Recorded metadata differs from disk (lockfile edited?) | Restore the lockfile from version control; investigate |
| `lockfile ... is invalid: digest does not match its pinned file list` | Lockfile was edited by hand | Restore from version control; never hand-edit digests |
| `signature exists but public key is missing` | Fail-closed: unsigned trust refused | Commit `skilllock.pub`, or remove the stale `.sig` deliberately |
| `signature does not verify` | Lockfile changed after signing, or wrong key | Re-sign with the right key after reviewing; investigate unexpected changes |
| `skill root component ... is a symlink` | A skill root redirects outside the project | Replace the symlink with a real directory inside the project |
| `contains a symlink / special file` | Unpinnable content inside a skill | Vendor the real files into the skill folder |
| `name SkillLock cannot pin safely` | Control character, backslash, trailing dot/space, or Windows reserved name (CON, NUL, ...) | Rename the file so it is representable on every OS |
| `Refusing to overwrite it and silently drop revocations` | Existing lockfile unreadable | Fix it, or `lock --force` to discard it explicitly |
| `flag --x is not valid for <command>` | Flag belongs to another command | See `skilllock --help`; flags are never silently ignored |
| `arguments must be valid UTF-8` | Non-UTF8 argv | Rename the path; SkillLock paths must be UTF-8 |
| `lockfile ... is inside the scanned skill root` | Trust file would pin itself | Put lock/key/sig in the project root |

## Questions

**Does SkillLock run or sandbox skills?** No. It pins, inspects, and
revokes. It never executes skill content and has no network access.
Pair it with a capability firewall for runtime enforcement.

**A clean audit means the skill is safe?** No. Permission inference is
heuristic pattern matching with evidence lines. A clean audit is evidence,
not a guarantee; review skills before first lock.

**Why did verify fail after a git checkout on Windows?** Exact-bytes
pinning: CRLF conversion is a change. Pin line endings with
`.gitattributes` (`* text=auto eol=lf` for skill folders) in mixed-OS teams.

**Can I commit the signing key?** Never. Commit `skilllock.lock`,
`skilllock.lock.sig`, and `skilllock.pub`. Keep `skilllock.key` secret
(it is created `0600` on Unix and gitignored by default templates).

**How do revocations travel?** In the lockfile. Anyone verifying with a
lockfile that records the revocation fails closed. A public revocation
registry is planned; it does not exist yet.

**What if two skills have the same name in different roots?** Both are
pinned (identity includes the source path). `revoke <name>` refuses as
ambiguous; revoke by digest instead.

## Lockfile schema versions and migration

- Schema `version: 1` is current. Readers reject unknown versions with a
  clear error rather than guessing.
- 0.1.0 lockfiles (with legacy `generated_at`) are still read by 0.2/0.3;
  the next `lock`/`update` rewrites them without the volatile field.
- Future schema versions will ship with a documented migration path:
  the new binary reads the old schema, `skilllock lock` rewrites in the
  new schema preserving revocations, and the changelog calls out any
  breaking change before release. Deprecations are announced at least
  one minor release before removal.

## Harness integration (Claude Code, Codex, OpenCode)

**Setup (copy-paste):**

```bash
skilllock lock                    # pin project skills
skilllock lock --global           # pin user-global skills
skilllock integrate claude-code   # pick your harness: claude-code | codex | opencode
```

**Codex hooks do nothing after integrate.** Codex skips new/changed
hooks until you trust them: run `/hooks` inside Codex and approve the
SkillLock hooks. Also check `.codex/config.toml` does not set
`hooks = false` (`integrate` warns if it does).

**The hook blocks everything / my global skills.** User-global skills
(`~/.claude/skills`, `~/.agents/skills`, `~/.config/opencode/skills`)
load in every project, so unpinned global skills block the gate.
Review them, run `skilllock lock --global`, or pass `--project-only`
to the hook command in your harness config to opt out explicitly.

**Can SessionStart block a bad skill?** No — in Claude Code and Codex
SessionStart can only warn/inject context, and OpenCode has no session
veto. SkillLock warns at SessionStart and hard-blocks at skill
invocation (`PreToolUse`/`UserPromptExpansion`/plugin throw).

**Can the agent just re-pin a tampered skill itself?** It tried, in a
live OpenCode test: blocked from the skill, the model ran
`skilllock update --yes` via its shell tool and approved its own
change. The gate now blocks agent shell calls invoking mutating
SkillLock commands (`update`, `lock`/`init`, `revoke`, `sign`,
`keygen`, `integrate`) and agent edits to `skilllock.lock`/trust
files, on Claude Code, Codex, and OpenCode. Read-only `verify`/
`list`/`audit` stay allowed. Detection is best-effort pattern
matching (paths, `env`/`sudo`/`sh -c` wrappers, chaining); a renamed
binary or dynamically constructed invocation is not detected — this
closes the direct self-approval path, it is not a sandbox. While
verification fails, shell calls are blocked entirely so `cat
.../SKILL.md` cannot read a tampered skill around the gate.

**Why exit 2?** Exit 1 is a non-blocking warning in Claude Code/Codex
hooks — the tool call proceeds. `skilllock hook` blocks with exit 2
plus a deny JSON payload, and fails closed on missing/corrupt
lockfiles and bad signatures. See docs/hook-research.md.

**I launched the agent from a subfolder.** Without `--root`, SkillLock
walks upward to the nearest `skilllock.lock`, like git/cargo.
