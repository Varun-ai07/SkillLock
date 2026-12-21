# Muse CLI — hooks protocol research

Researched 2026-12-22 (IST) from official OpenAI sources only for normative claims.
The canonical hooks URL `https://developers.openai.com/codex/hooks` now resolves to
the ChatGPT Learn docs page fetched for this research:
<https://learn.chatgpt.com/docs/hooks> (page crawled 2026-12-21 20:17 UTC).
Other official sources:

- Hooks: <https://learn.chatgpt.com/docs/hooks>
- Build skills: <https://learn.chatgpt.com/docs/build-skills>
- Configuration Reference: <https://learn.chatgpt.com/docs/config-file/config-reference>
- Generated hook schemas (openai/codex, `main`):
  <https://github.com/openai/codex/tree/main/codex-rs/hooks/schema/generated>

> Caveat from OpenAI itself: "The linked `main` branch schemas may include hook
> fields that are not in the current release. Use this page as the release
> behavior reference." (Hooks page, closing note.)

## TL;DR

Yes — Codex supports a full Claude-Code-style hooks system. It is **enabled by
default** (no opt-in needed in current releases), configured in `hooks.json`
and/or inline `[hooks]` in `config.toml`, receives one JSON object on stdin,
and can block via **exit code 2 + stderr** or a **JSON decision on stdout**
(`hookSpecificOutput.permissionDecision: "deny"` for `PreToolUse`). The catch
for any installer: **every new or changed non-managed hook must be reviewed and
trusted by the user in `/hooks` before it runs**, and project hooks additionally
require the project `.codex/` layer to be trusted. There is **no dedicated
skill-invocation hook event**.

## 1. Does Codex support hooks? Events, stability, exact config

### Events (14 documented)

From the official Hooks page ("Hooks run at different points in a conversation"):

| When | Events |
| --- | --- |
| During a turn | `PreToolUse`, `PermissionRequest`, `PostToolUse`, `PreCompact`, `PostCompact`, `UserPromptSubmit`, `SubagentStop`, `Stop` |
| For each model request attempt | `PreModelRequest`, `PostModelRequest` |
| When you interrupt an active turn | `Interrupt` (doesn't run for subagents) |
| When a session or subagent starts | `SessionStart`, `SubagentStart` |
| When the main thread ends | `SessionEnd` (doesn't run for subagents) |

So all five asked about exist: `SessionStart`, `PreToolUse`, `PostToolUse`,
`UserPromptSubmit`, `Stop` — plus 9 more.

Matcher support (regex `matcher` field; `"*"`, `""`, or omitted = match all):

- `PreToolUse` / `PostToolUse` / `PermissionRequest`: matcher filters **tool name**
  (e.g. `Bash`, `^apply_patch$`, `Edit|Write`, `mcp__filesystem__read_file`).
  For `apply_patch`, `Edit`/`Write` are matcher aliases; input still reports
  `tool_name: "apply_patch"`.
- `SessionStart`: matcher filters `source` (`startup|resume|clear|compact|fork`).
- `PreCompact`/`PostCompact`: `manual|auto`. `SessionEnd`: `reason` (currently
  only `other`). `SubagentStart`/`SubagentStop`: subagent type.
- `UserPromptSubmit`, `Stop`, `Interrupt`, `PreModelRequest`,
  `PostModelRequest`: matcher not supported / ignored.

Tool coverage for `PreToolUse`/`PostToolUse`: shell commands and unified exec
(match as `Bash`), `apply_patch`, MCP tools called by the model (including from
code mode), and other local function tools (match by function name;
`spawn_agent` also matches `Agent`). **Not covered:** hosted tools such as
`WebSearch`, direct MCP-App `tools/call`, `write_stdin` polls (no second
`PreToolUse`). OpenAI's own warning: "Treat tool hooks as a useful guardrail,
not a complete enforcement boundary."

### Stable or experimental / feature-flagged?

- The official Hooks page presents hooks as a normal, **enabled-by-default**
  feature with no experimental/under-development warning: "Hooks are enabled
  by default. To turn them off in `config.toml`, set: `[features] hooks = false`."
- The Configuration Reference lists `features.hooks` (boolean): "Enable
  lifecycle hooks loaded from `hooks.json` or inline `[hooks]` config.
  `features.codex_hooks` is a deprecated alias." Notably it does **not** attach
  an "(experimental; …)" or "(stable; on by default)" qualifier to
  `features.hooks`, unlike neighbouring keys that carry one — so the official
  docs establish "on by default, disable via flag" but do not print a maturity
  label for it on either page fetched.
- Exact flag: canonical key is **`hooks`** under `[features]`; legacy
  **`codex_hooks`** still works as a deprecated alias. To explicitly enable
  (harmless, and useful against an older/overridden config):

  ```toml
  [features]
  hooks = true
  ```

  To disable: `hooks = false`. Admins can force off (or pin on for managed
  hooks) in `requirements.toml` with `[features].hooks = false/true`, and
  `allow_managed_hooks_only = true` there skips user/project/session/plugin
  hooks while keeping managed ones.
- Historical note (why old guides differ): older releases required
  `[features] codex_hooks = true` opt-in. That is no longer the documented
  behaviour; do not ship instructions that depend on the old key.

### Where hooks live (exact paths)

"Local Codex looks for `hooks.json` in the locations below. In each directory,
you can also declare hooks inline under `[hooks]` in `config.toml`."

| Scope | `hooks.json` location |
| --- | --- |
| System (macOS/Linux) | `/etc/codex/hooks.json` |
| System (Windows) | `%ProgramData%\OpenAI\Codex\hooks.json` |
| User | `$CODEX_HOME/hooks.json` — i.e. `~/.codex/hooks.json` when `CODEX_HOME` is unset (`%USERPROFILE%\.codex\hooks.json` on Windows) |
| Trusted project | `.codex/hooks.json` (i.e. `<repo>/.codex/hooks.json`) |

Details that matter for an installer:

- Yes, **`<repo>/.codex/hooks.json` exists** as a first-class location, and
  **`~/.codex/hooks.json`** is the user-level one.
- Codex checks `.codex` directories from the project root down to the working
  directory and loads hooks **only from trusted project layers**; user/system
  hooks still load in untrusted projects. In a linked Git worktree, a project
  layer can read hooks from the corresponding directory in the main checkout.
- Matching hooks from **all** sources run (layers don't override each other);
  registering the same command twice can run it twice. If one layer has both
  `hooks.json` and inline `[hooks]`, Codex loads both and warns at startup —
  prefer one format per layer.
- Multiple matching command hooks for the same event launch **concurrently**;
  one hook can't prevent another matching hook from starting.
- Enabled plugins can bundle hooks via their manifest or a default
  `hooks/hooks.json` in the plugin root (`.codex-plugin/plugin.json` `hooks`
  entry can override). Plugin hooks get `PLUGIN_ROOT`/`PLUGIN_DATA` (plus
  `CLAUDE_PLUGIN_ROOT`/`CLAUDE_PLUGIN_DATA` compat) env vars and go through the
  same trust review.
- Admins can declare managed hooks under `[hooks]` in `requirements.toml`
  (with `managed_dir` / `windows_managed_dir` for script location; that setting
  does not add a `hooks.json` search path).

### `hooks.json` schema (three levels: event → matcher group → handlers)

```json
{
  "description": "Optional lifecycle hooks for this workspace.",
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          {
            "type": "command",
            "command": "/usr/bin/python3 \"$(git rev-parse --show-toplevel)/.codex/hooks/pre_tool_use_policy.py\"",
            "timeout": 30,
            "statusMessage": "Checking Bash command"
          }
        ]
      }
    ],
    "SessionStart": [
      {
        "matcher": "startup|resume",
        "hooks": [
          { "type": "command", "command": "python3 ~/.codex/hooks/session_start.py" }
        ]
      }
    ]
  }
}
```

Handler fields (command hooks):

- `type`: `"command"` (supported) or `"mcp_tool"` (supported; calls a tool on an
  already-connected MCP server, fields `server`, `tool`, optional `input`
  argument templates with `${field.nested}` expansion, `timeout`,
  `statusMessage`). `prompt` and `agent` handlers are **parsed but skipped**.
- `command`: shell command string. Runs with the session `cwd` as working
  directory — OpenAI recommends resolving repo-local scripts from the git root
  rather than a relative `.codex/hooks/...` path, since Codex may start in a
  subdirectory.
- `commandWindows` (TOML: `command_windows` or `commandWindows`): optional
  Windows-only command override.
- `timeout`: seconds; default `600` for most hooks. `SessionEnd` and
  `Interrupt` default to `1`s, max `3`s.
- `statusMessage`: optional UI message.
- `async`: `true` runs in the background (same input/matcher/trust/timeout);
  background hooks **can't block/approve/rewrite** — output is delivered at the
  next safe point. Max 8 concurrent background hooks per session;
  `SessionEnd` always runs synchronously.
- `additionalContextLimit`: per-handler token threshold (default ~2500) before
  `additionalContext` is spilled to `<temp_dir>/hook_outputs/<session_id>/<uuid>.txt`
  with a head/tail preview; `0` passes full context through. (Don't return
  secrets in hook output — oversized output is written to disk.)
- Top-level `description` is optional metadata; it doesn't affect execution.

Equivalent inline TOML in `config.toml`:

```toml
[[hooks.PreToolUse]]
matcher = "^Bash$"

[[hooks.PreToolUse.hooks]]
type = "command"
command = '/usr/bin/python3 "$(git rev-parse --show-toplevel)/.codex/hooks/pre_tool_use_policy.py"'
timeout = 30
statusMessage = "Checking Bash command"
```

## 2. Blocking semantics: exit codes, JSON decisions, stderr

### Exit codes

- **Exit `0`**: success. "Exit `0` with no output is treated as success and
  Codex continues." With stdout, interpretation is per-event (JSON decision /
  context, or plain text as context for `SessionStart`, `SubagentStart`,
  `UserPromptSubmit`; plain text is **ignored** for `PreToolUse`,
  `PermissionRequest`, `PostToolUse`, `PreCompact`, `PostCompact`, and
  **invalid** for `Stop`, `SubagentStop`, `Interrupt`, which expect JSON on
  exit 0).
- **Exit `2` + reason on `stderr`**: the blocking/continuation signal, where
  the event supports it:
  - `PreToolUse`: blocks the tool call; stderr is the blocking reason.
  - `UserPromptSubmit`: blocks the prompt; stderr is the reason.
  - `PostToolUse`: feedback — Codex records it, replaces the tool result with
    the feedback, and continues the model from it (doesn't undo side effects).
  - `Stop` / `SubagentStop`: **continuation**, not rejection — Codex keeps
    going, using the reason as a new continuation prompt.
- **Exit `1` / other non-zero, timeout, malformed output**: the official page
  does **not** define a distinct exit-1 contract. What it does document is
  fail-open behaviour for hook errors:
  - Unsupported output fields on `PreToolUse` (e.g. `permissionDecision:
    "ask"`, legacy `decision: "approve"`, `continue: false`, `stopReason`,
    `suppressOutput`): "Codex marks the hook run as failed, reports the error,
    and **continues the tool call**."
  - MCP tool hooks: "Errors, missing servers, and unavailable tools don't
    block the operation."
  - Cloud-orchestration section: "A `PreToolUse` error, timeout, or malformed
    response can let the tool run."
  - `SessionEnd`: timeout/error is reported as a hook failure (advisory only).

  **Practical rule: never rely on exit 1 (or a crash) to block.** A guard hook
  must deliberately exit `2` with the reason on stderr, or exit `0` with an
  explicit JSON deny. Anything else should be assumed to fail open.

### JSON stdout decisions

`PreToolUse` deny (canonical shape):

```json
{
  "hookSpecificOutput": {
    "hookEventName": "PreToolUse",
    "permissionDecision": "deny",
    "permissionDecisionReason": "Destructive command blocked by hook."
  }
}
```

- Yes, `permissionDecision: "deny"` is real and current.
- Older shape also accepted for `PreToolUse`: `{ "decision": "block", "reason": "…" }`.
- `permissionDecision: "allow"` + `updatedInput` rewrites the call (for
  `Bash`/`apply_patch`, `updatedInput` must include string `command`; for
  MCP/other tools it's the replacement arguments object). `updatedInput` with
  any other decision is an error.
- `hookSpecificOutput.additionalContext` adds model-visible context without
  blocking. `systemMessage` is surfaced as a UI/event-stream warning.
- `permissionDecision: "ask"` is parsed but **not supported** — returning it
  fails the hook run and the tool call continues (fail-open trap).

`PermissionRequest` uses a different shape (not `permissionDecision`):

```json
{ "hookSpecificOutput": { "hookEventName": "PermissionRequest",
  "decision": { "behavior": "deny", "message": "Blocked by repository policy." } } }
```

(`behavior: "allow"` approves without the prompt; no decision = normal prompt;
any `deny` wins across hooks. Returning `updatedInput`/`updatedPermissions`/
`interrupt` here "fail[s] closed today" per the docs.)

Other events:

- `UserPromptSubmit` block: `{ "decision": "block", "reason": "…" }` (or exit 2).
  Plain-text stdout / `additionalContext` adds developer context.
- `PostToolUse`: `{ "decision": "block", "reason": "…", "hookSpecificOutput":
  { "hookEventName": "PostToolUse", "additionalContext": "…" } }`, or exit 2;
  `continue: false` stops normal processing of the original result.
  `updatedMCPToolOutput`/`suppressOutput` parsed but unsupported → hook failed,
  normal processing continues.
- `Stop`/`SubagentStop` continue: `{ "decision": "block", "reason": "…" }` or
  exit 2. `continue: false` from any matching hook takes precedence over
  continuation decisions.
- Common output fields (for `SessionStart`, `PreCompact`, `PostCompact`,
  `UserPromptSubmit`, `SubagentStop`, `Stop`; `SubagentStart` accepts the
  `systemMessage`/context shape but `continue: false` doesn't stop it):

  ```json
  { "continue": true, "stopReason": "optional",
    "systemMessage": "optional", "suppressOutput": false }
  ```

  `continue: false` marks the hook run stopped (for `PreCompact` it stops
  before compacting; `PostCompact` stops after; compact-`SessionStart`
  `continue: false` ends the turn without another model request).
  `suppressOutput` is parsed but not yet implemented.
- `PreModelRequest`/`PostModelRequest` output is diagnostic only — can't block
  or change context. `Interrupt` output can't prevent interruption (exit 0,
  optional `systemMessage` JSON only). `SessionEnd` output is advisory.

### stderr handling

stderr is the reason channel **only** paired with exit `2` (blocking /
feedback / continuation reason, per event above). The docs give stderr no
role on exit 0; decisions and context go on stdout.

## 3. Stdin payload fields

"Every command hook receives one JSON object on `stdin`." Shared fields:

| Field | Type | Meaning |
| --- | --- | --- |
| `session_id` | string | Current Codex session id (subagent hooks use the parent session id) |
| `transcript_path` | string \| null | Session transcript path, if any (format explicitly **not** a stable interface) |
| `cwd` | string | Working directory for the session |
| `hook_event_name` | string | Current hook event name |
| `model` | string | Active model slug (Codex-specific extension) |

`permission_mode` (`default` | `acceptEdits` | `plan` | `dontAsk` |
`bypassPermissions`) is also included on `SessionStart`, `PreToolUse`,
`PermissionRequest`, `PostToolUse`, `UserPromptSubmit`, `SubagentStart`,
`SubagentStop`, `Stop`, and `Interrupt`. Turn-scoped hooks add `turn_id`
(Codex-specific extension).

Event-specific additions:

| Event | Extra fields |
| --- | --- |
| `SessionStart` | `source`: `startup` \| `resume` \| `clear` \| `compact` \| `fork` |
| `SessionEnd` | `reason`: `other` (only value currently) |
| `PreToolUse` | `turn_id`, `tool_name`, `tool_use_id`, `tool_input` (JSON; `Bash`/`apply_patch` use `tool_input.command`; MCP/other tools send their arguments) |
| `PermissionRequest` | `turn_id`, `tool_name`, `tool_input`, optional `tool_input.description` (string \| null; don't rely on it for every tool) |
| `PostToolUse` | `turn_id`, `tool_name`, `tool_use_id`, `tool_input`, `tool_response` (JSON; MCP result / model-facing output) |
| `UserPromptSubmit` | `turn_id`, `prompt` (string) |
| `PreCompact` / `PostCompact` | `turn_id`, `trigger`: `manual` \| `auto` |
| `SubagentStart` | `turn_id`, `agent_id`, `agent_type`, `permission_mode` |
| `SubagentStop` | `turn_id`, `agent_id`, `agent_type`, `agent_transcript_path` (string \| null), `stop_hook_active` (bool), `last_assistant_message` (string \| null) |
| `Stop` | `turn_id`, `stop_hook_active` (bool), `last_assistant_message` (string \| null) |
| `Interrupt` | `turn_id`, `permission_mode` |
| `PreModelRequest` | model + `turn_id`, plus `agent_id`/`agent_type` when available |
| `PostModelRequest` | same, plus `status` (`completed`\|`failed`\|`cancelled`), `error` (string \| null), `token_usage` (counts \| null) |

Exact wire format: generated schemas in openai/codex at
<https://github.com/openai/codex/tree/main/codex-rs/hooks/schema/generated>
(per-event `*.command.input.schema.json` / `*.command.output.schema.json`),
with OpenAI's caveat that `main` may be ahead of the current release.

## 4. Skills in Codex: discovery, loading, hook events

Source: <https://learn.chatgpt.com/docs/build-skills>

### Discovery directories (documented)

"Codex reads skills from repository, user, admin, and system locations. For
repositories, Codex scans `.agents/skills` in every directory from your current
working directory up to the repository root."

| Scope | Location |
| --- | --- |
| REPO | `$CWD/.agents/skills`, each parent up to `$REPO_ROOT/.agents/skills` |
| USER | `$HOME/.agents/skills` (i.e. `~/.agents/skills`) |
| ADMIN | `/etc/codex/skills` |
| SYSTEM | Bundled with Codex (includes `skill-creator`, `skill-installer`; enabled by default) |

- So: **project = `.agents/skills/`** (scanned CWD → repo root), **global =
  `~/.agents/skills/`**. Both confirmed.
- **`$CODEX_HOME/skills` (`~/.codex/skills`) is not listed** as a discovery
  location on the official Build skills page. Do not document it as a
  supported install target for hand-authored skills; the documented user dir
  is `$HOME/.agents/skills`. (The bundled `$skill-installer` exists for curated
  skills; the page does not state its on-disk destination.)
- Same-name skills are not merged; both can appear in selectors. Symlinked
  skill folders are followed. Codex detects skill changes automatically
  (restart if an update doesn't appear).
- A skill is a directory with `SKILL.md` (required `name` + `description`
  frontmatter) plus optional `scripts/`, `references/`, `assets/`, and
  optional `agents/openai.yaml` (UI metadata, `policy.allow_implicit_invocation`,
  tool dependencies). Skills build on the open agent skills standard.
- Disable without deleting: `[[skills.config]]` entries (`path` or `name`
  selector, `enabled = false`) in `~/.codex/config.toml`; bundled system skills
  can be turned off per trusted project with `[skills.bundled] enabled = false`.

### How skills load / activate

- **Progressive disclosure**: Codex starts with a list of available skills and
  reads the full `SKILL.md` only when one is selected. Version nuance: CLI
  0.175.0 included name+location+description in the initial list; **from
  0.176.0 the default initial list is names + locations only** (restore
  descriptions with `[features] omit_skill_descriptions = false` in
  `~/.codex/config.toml` + restart). Initial list budget: up to 2% of context
  window (8,000 chars if window unknown; `skills.max_context_tokens` up to
  10,000 tokens); descriptions are shortened first, then skills omitted with a
  warning. The budget doesn't apply to a selected skill's `SKILL.md`.
- **Explicit invocation**: `/skills` or `$skill-name` mention in CLI/IDE
  (`@` in ChatGPT).
- **Implicit invocation**: by default the model can select a skill when its
  `name` matches the task (`allow_implicit_invocation: false` in
  `agents/openai.yaml` disables this; explicit `$skill` still works).

### Hook event for skill invocation?

**No.** The 14 documented hook events contain no skill-selection/invocation
event, and the Build skills page documents no hook integration. The only
hook-visible surface around skills is indirect: if executing a skill leads to
shell commands, `apply_patch` edits, MCP calls, or other local function tools,
those tool calls pass through `PreToolUse`/`PostToolUse` like any other tool
call — but skill *selection/loading itself* (reading `SKILL.md`) has no
documented hook. A `SessionStart` hook (matcher `startup|resume|…`) is the
documented point to inject context/verify state at session start, and
`UserPromptSubmit` sees the raw `prompt` (which would contain a `$skill`
mention as typed) — neither is a skill-invocation event and neither carries a
skill name/path field.

## 5. Trust / security model

Yes — project hooks require user trust, at **two** distinct layers:

1. **Project-layer trust (loading):** "Codex checks `.codex` directories from
   the project root to the working directory and loads hooks only from trusted
   project layers." In an untrusted repo, `<repo>/.codex/hooks.json` (and
   inline `[hooks]` in `<repo>/.codex/config.toml`) simply don't load; user
   and system hooks still do. The Configuration Reference says the same for
   project config generally: "Codex loads project-scoped config files only
   when you trust the project."
2. **Per-hook-definition trust (execution):** applies to **all** non-managed
   hooks, user-level included — not just project ones:
   - "Non-managed hooks must be reviewed and trusted before they run."
   - "Before a non-managed hook can run, Codex requires you to review and trust
     the exact hook definition. Codex records trust against the hook's current
     hash, so new or changed hooks are marked for review and skipped until
     trusted."
   - Review/trust/disable via **`/hooks`** in the CLI (desktop: **Review
     hooks** in the composer or **Settings > Hooks**). If hooks need review at
     startup, Codex prints a warning telling you to open `/hooks`.
   - Plugin hooks: same review; if a plugin update changes a bundled script,
     re-review is required even if the hook definition is unchanged.

Exceptions / admin controls:

- **Managed hooks** (system, MDM, cloud, or `requirements.toml` sources) are
  "trusted by policy, and can't be disabled from the user hook browser."
- `--dangerously-bypass-hook-trust`: runs enabled hooks without persisted
  trust for that one invocation — documented for automation that already vets
  hook sources outside Codex.
- `[features] hooks = false` turns hooks off; admins can force that in
  `requirements.toml`, pin `hooks = true` to enforce managed hooks, or set
  `allow_managed_hooks_only = true` to ignore user/project/session/plugin
  hooks entirely.
- Enforcement honesty: hosted tools (e.g. `WebSearch`) and some specialized
  tool paths bypass tool hooks, background (`async`) hooks can't block, and
  hook errors/timeouts/malformed output can fail open (§2). OpenAI: "Treat
  tool hooks as a useful guardrail, not a complete enforcement boundary."

### Implication for SkillLock-style installation

An installer can write `~/.codex/hooks.json` (or `<repo>/.codex/hooks.json`)
and it will be *discovered*, but it will **not run** until the user opens
`/hooks` and trusts the exact definition (and, for repo hooks, trusts the
project). Any install flow must surface that manual trust step; silently
writing the file and claiming enforcement would be false. Likewise, editing
an already-trusted hook (changing its hash) silently disables it until
re-trusted — installers that update hooks must tell the user to re-review.

## Sources

- Hooks — ChatGPT Learn (official; canonical
  `https://developers.openai.com/codex/hooks` resolves here):
  <https://learn.chatgpt.com/docs/hooks>
- Build skills — ChatGPT Learn (official):
  <https://learn.chatgpt.com/docs/build-skills>
- Configuration Reference — ChatGPT Learn (official):
  <https://learn.chatgpt.com/docs/config-file/config-reference>
- Generated hook schemas — openai/codex `main` (official repo; may be ahead
  of release): <https://github.com/openai/codex/tree/main/codex-rs/hooks/schema/generated>
