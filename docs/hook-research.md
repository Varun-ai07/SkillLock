# Harness hook protocols — research summary

Verified against official documentation on 2026-12-22 before implementing
`skilllock hook` / `skilllock integrate`. Full per-harness notes with
citations: [Claude Code](hook-research-claude.md) ·
[Codex](hook-research-codex.md) · [OpenCode](hook-research-opencode.md).

## The fail-open trap (why `verify` alone is not a hook)

Claude Code and Codex `PreToolUse` hooks treat **exit 1 as a non-blocking
warning** — the tool call proceeds. Blocking requires **exit 2** (stderr
is the reason) and/or stdout JSON
`{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":"…"}}`.
`skilllock hook` emits both, so either mechanism alone still blocks.
Sources: https://code.claude.com/docs/en/hooks ·
https://learn.chatgpt.com/docs/hooks

## Per harness

| | Claude Code | Codex CLI | OpenCode |
|---|---|---|---|
| Config | `.claude/settings.json` | `.codex/hooks.json` | `.opencode/plugins/skilllock.ts` |
| Hard gate | `PreToolUse` matcher `Skill`; `UserPromptExpansion` (typed `/skill` bypasses PreToolUse); `PreSkillShellCommand` (injected shell) | `PreToolUse` (no skill-invocation event exists) | plugin `tool.execute.before` on `skill` tool; throwing blocks |
| SessionStart | warn only (`additionalContext`), cannot block | warn/context only | no session veto exists |
| Crash/timeout | fails open unless `"onFailure":"block"` (v2.1.295+) — integrate sets it | errors fail open; guard must exit 2 / deny | plugin throw blocks; subprocess failure = block in our plugin |
| Trust step | none beyond settings | **new/changed hooks are skipped until trusted in `/hooks`** | none |
| Global skills | `~/.claude/skills` | `~/.agents/skills` | `~/.config/opencode/skills`, `~/.claude/skills`, `~/.agents/skills` |

OpenCode has two incompatible plugin APIs (V1 returned hooks object vs V2
`Plugin.define` + `ctx.tool.hook`); the generated plugin supports both
from one entrypoint. Sources: https://opencode.ai/docs/plugins ·
https://opencode.ai/v1/docs/plugins/ ·
https://opencode.ai/docs/build/plugins/migrate-v1

## Honest limits

- Hooks only fire where the harness supports them and the user has not
  disabled them (`disableAllHooks`, `hooks = false`, untrusted Codex
  hooks, `--dangerously-bypass-hook-trust`).
- SessionStart cannot block in any of the three; skill *descriptions*
  are already in context by then. The hard gate is at invocation.
- After a skill loads, supporting files are read via ordinary tools;
  the OpenCode plugin also gates `SKILL.md`/skill-path reads, Claude
  Code/Codex gates are invocation-time (plus every PreToolUse for Codex).
- Plugin/enterprise/managed skill sources are out of scope for the
  project+global lockfiles.
