# Claude Code hooks protocol — official-docs research

Researched 2026-12-22 (IST) from official Anthropic / Claude Code docs only for
normative claims. Where the official reference does not document a field, that
is flagged explicitly instead of guessed.

## Sources

- **[HOOKS]** Hooks reference — https://code.claude.com/docs/en/hooks?adset_id=120251281793220235
  (exact URL returned by search; the `adset_id` query is a tracking parameter
  on the canonical hooks-reference page)
- **[GUIDE]** Automate actions with hooks — https://code.claude.com/docs/en/hooks-guide
- **[SKILLS]** Extend Claude with skills — https://code.claude.com/docs/en/skills

Note: `docs.anthropic.com` searches returned no Claude Code hooks page; the
current official home is `code.claude.com/docs/en/…` per the results above.

---

## 1. Hook events: SessionStart, PreToolUse — timing and stdin JSON

Command hooks receive event JSON on **stdin**; HTTP hooks receive the same JSON
as the POST body. [HOOKS, "Hook lifecycle" / "Hook input and output"]

### When they fire

| Event | When it fires | Cadence |
|---|---|---|
| `SessionStart` | "When a session begins or resumes" — also `/clear`, compaction, fork (see matchers below) | per session |
| `PreToolUse` | "Before a tool call executes. Can block it"; more precisely "after Claude creates tool parameters and before processing the tool call" | every tool call in the agentic loop, **except `EndConversation`**, which skips Pre/PostToolUse |

[HOOKS, lifecycle table; PreToolUse section]

SessionStart matcher values (= `source`): `startup` (new session), `resume`
(`--resume`/`--continue`/`/resume`), `clear` (`/clear`), `compact` (auto or
manual compaction), `fork` (`--fork-session`, `/fork`, `/branch`, …).
Only `type: "command"` and `type: "mcp_tool"` hooks are supported on
SessionStart, and at launch (incl. `--continue`/`--resume`) `mcp_tool` hooks
are **skipped** because MCP servers are not yet available — use `command` for
anything needed at launch. Synchronous SessionStart hooks finish before the
first prompt is sent, so their context is present. [HOOKS, SessionStart]

PreToolUse matches on tool name: built-ins such as `Bash`, `PowerShell`,
`Edit`, `Write`, `Read`, `Glob`, `Grep`, `Agent`, `Workflow`, `WebFetch`,
`WebSearch`, `AskUserQuestion`, `ExitPlanMode`, and any MCP tool
(`mcp__<server>__<tool>`). It does **not** fire for: `EndConversation`,
skill-injected shell commands (see §4), or `@file` mentions inserted into the
prompt (no tool call happens, including no `Read`). [HOOKS, PreToolUse]

### Common stdin fields (all events)

| Field | Meaning |
|---|---|
| `session_id` | current session identifier |
| `transcript_path` | path to conversation JSON (written async, may lag) |
| `cwd` | current working directory when the hook is invoked (follows `cd`/worktree entry) |
| `hook_event_name` | name of the event that fired |
| `permission_mode` | `"default"`, `"plan"`, `"acceptEdits"`, `"auto"`, `"dontAsk"`, or `"bypassPermissions"` — **not all events receive it** |
| `prompt_id` | UUID of current user prompt; absent until first user input |
| `agent_id` / `agent_type` | present inside subagents / with `--agent` |
| `effort` (`{level}`), `model`, `context_window`, `scratchpad_dir` | present on some events / versions (see reference for gating) |

[HOOKS, "Common input fields"]

### PreToolUse-specific stdin fields

In addition to the common fields: **`tool_name`**, **`tool_input`**,
**`tool_use_id`** (plus `mcp_server: {name, source}` for MCP tools,
v2.1.274+). `tool_input` shape depends on the tool, e.g.:

- `Bash`: `{command, description?, timeout? (ms), run_in_background?}`
- `Read`/`Write`/`Edit`: `tool_input.file_path` is **always absolute**
  (`~` and relative paths are expanded before hooks run; Windows uses
  backslash separators — normalize before comparing)
- `Read`: `{file_path, offset?, limit?}`; `Write`: `{file_path, content}`;
  `Edit`: `{file_path, old_string, new_string, replace_all?}`

[HOOKS, "PreToolUse input"]

Assembled example (field names per reference; values illustrative):

```json
{
  "session_id": "…",
  "transcript_path": "/…/transcript.json",
  "cwd": "/path/to/project",
  "hook_event_name": "PreToolUse",
  "permission_mode": "default",
  "tool_name": "Bash",
  "tool_input": { "command": "npm test" },
  "tool_use_id": "…"
}
```

### SessionStart-specific stdin fields

In addition to the common fields: **`source`**
(`"startup"|"resume"|"clear"|"compact"|"fork"`), and optionally `model`,
`agent_type`, `session_title`. On `resume`/`fork` with a prior response, also
`seconds_since_last_response`, `context_tokens`,
`prompt_cache_likely_expired`, `estimated_cache_write_usd` (v2.1.251+).
No `tool_name`/`tool_input` — it is not a tool event. [HOOKS, "SessionStart input"]

---

## 2. Blocking semantics: exit codes and JSON decisions

### Exit codes (command hooks)

General rule [HOOKS, "Exit code output"]:

- **Exit 0** — success. Any JSON printed to stdout is applied; the action
  proceeds unless those fields block/deny it. This is the intended exit code
  when printing JSON. Exit 0 with **no output** on PreToolUse = no decision:
  the call continues through the normal permission flow (silence does **not**
  approve). Plain-text stdout on SessionStart (and UserPromptSubmit etc.) is
  added to Claude's context. Invalid/unparseable JSON on exit 0 = non-blocking
  error, action proceeds (unless `onFailure: "block"`, below).
- **Exit 2** — blocking error **on events that can block**. The block message
  is the hook's **stderr**.
- **Any other exit code (incl. 1)** — non-blocking error; action proceeds,
  *unless* (a) stdout is a JSON object passing schema validation — then the
  JSON fields alone decide and the exit code is ignored (e.g. PreToolUse
  exit 1 + valid `deny` JSON still denies) — or (b) the hook sets
  `"onFailure": "block"` (v2.1.295+), in which case failure/timeout/
  can't-start/invalid-output does what exit 2 does on that event.
  "Exit code 1 without valid JSON output is a non-blocking error… To enforce
  a policy, use `exit 2`."

Stdout must be exactly one JSON object (nothing around it but whitespace) to
be read as JSON; otherwise it is plain text or a parse failure. `additionalContext`,
`systemMessage`, `initialUserMessage` and plain stdout are each capped at
10,000 characters. [HOOKS, "Exit code 0" / "JSON output"]

### Per-event effect

| | PreToolUse | SessionStart |
|---|---|---|
| Can block? | **Yes** — exit 2 blocks the tool call; Claude sees stderr as the denial reason (prefixed with event/tool/hook command) | **No** — "No blocking or decision control" |
| Exit 2 | blocks (see precedence below) | session proceeds; stderr shown to the **user only** under a `<hook name> hook failed` notice |
| Exit 0 + plain stdout | no decision (normal permission flow) | stdout added to Claude's context |
| Exit 0 + JSON | `permissionDecision` decision (below) | `additionalContext` etc. (below) |
| Exit 1 / other, no valid JSON | non-blocking; call proceeds (hook-failed notice) unless `onFailure:"block"` | non-blocking; session proceeds |
| Timeout | does **not** block; call continues through normal permission flow, unless `onFailure:"block"` — "don't count on a stalled hook to act as a gate" | output discarded on timeout (general rule) |

[HOOKS, "Exit code 2 behavior per event", "Decision control", "Timeouts",
"Block the action when a hook fails"]

### PreToolUse JSON decision — exact schema

Exit **0** and print one JSON object. The decision lives inside
`hookSpecificOutput`, which **requires `hookEventName`** set to the event name:

```json
{
  "hookSpecificOutput": {
    "hookEventName": "PreToolUse",
    "permissionDecision": "deny",
    "permissionDecisionReason": "Blocked by SkillLock: skill content changed since lockfile was written"
  }
}
```

Fields [HOOKS, "PreToolUse decision control"]:

- `permissionDecision`: `"allow"` | `"deny"` | `"ask"` | `"defer"`
  - `allow` — skips the permission prompt, **except** actions no mode
    auto-approves, network-path reads, `always_ask` SDK tools; and **deny/ask
    permission rules are still evaluated regardless of the hook result** —
    `allow` does not override them. (`AskUserQuestion`/`ExitPlanMode` also
    need `updatedInput` paired with `allow`.)
  - `deny` — prevents the tool call; blocks even in `bypassPermissions` /
    `--dangerously-skip-permissions` [GUIDE].
  - `ask` — prompts the user to confirm (prompt labels the hook source,
    e.g. `[settings]`, `[plugin:<name>]`, `[skill]`).
  - `defer` — ends the turn so the call can be resumed later; requires
    non-interactive `-p` mode (in interactive sessions it falls through to
    the normal permission flow).
- `permissionDecisionReason`: for `deny`, shown to Claude; for `ask`, may be
  shown in the permission prompt (in a `-p` run where the call is denied for
  lack of a prompter, Claude reads it in the tool result); for
  `allow`/`defer`, debug log only.
- `updatedInput` (optional): replaces the **entire** tool-input object before
  execution (include unchanged fields); combine with `allow`/`ask`.
- `additionalContext` (optional): string added to Claude's context alongside
  the tool result.

Deprecated: top-level `decision`/`reason` on PreToolUse (`"approve"`→`"allow"`,
`"block"`→`"deny"`). Use `hookSpecificOutput.permissionDecision` /
`permissionDecisionReason`. [HOOKS]

Universal JSON fields (all events, some discard them): `continue` (default
`true`; `false` ends Claude's turn after the hook — it does **not** by itself
block a PreToolUse call), `stopReason`, `systemMessage` (shown to user),
`terminalSequence`, `suppressOutput` (no effect). [HOOKS, "JSON output"]

### SessionStart JSON output

Context only — no decision fields:

```json
{
  "hookSpecificOutput": {
    "hookEventName": "SessionStart",
    "additionalContext": "…text added at start of conversation, before first prompt…"
  }
}
```

Also accepted in `hookSpecificOutput`: `initialUserMessage` (`-p`/SDK/VS Code/
cloud), `sessionTitle` (source startup/resume/fork), `watchPaths` (absolute
paths for FileChanged), `reloadSkills` (boolean — re-scan skill/command dirs
after SessionStart hooks; needed if the hook installs skills into
`~/.claude/skills/` or `.claude/skills/`, since discovery normally runs before
SessionStart hooks finish). Plain-text stdout is equivalent to
`additionalContext` for a context-only hook. [HOOKS, "SessionStart decision
control", "Add context for Claude"]

### Precedence when signals conflict

1. **Multiple PreToolUse hooks**: `deny` > `defer` > `ask` > `allow`.
   An exit-2 hook routes the same as `deny`. [HOOKS, PreToolUse decision control]
2. **Exit 2 vs JSON in the same hook**: exit 2 wins for blocking — even a
   valid-JSON `"allow"` (or `continue: false`) does not let a PreToolUse call
   through. If the JSON itself makes a blocking decision, that decision's
   reason is used instead of stderr. (`continue: false` taking precedence
   over exit 2 applies to Stop/SubagentStop-style events, not PreToolUse.)
3. **Other exit code + valid JSON**: JSON fields decide, exit code ignored —
   except hooks with `onFailure: "block"`, where it counts as failure
   (and on Windows without Git Bash, shell-form PreToolUse hooks with
   `onFailure` unset can block on failure).
4. **Hook vs permission rules**: hook `deny` is final (even bypass mode);
   hook `allow` does **not** skip deny/ask rules.
5. Choose one approach per hook: exit codes alone, or exit 0 + JSON.
   [HOOKS, "Exit code output", "JSON output"]

For a fail-closed gate, the docs' pattern is: JSON `deny` (or exit 2) **plus**
`"onFailure": "block"` and an explicit `timeout`, so crashes/timeouts also
block instead of failing open (v2.1.295+ for `onFailure`).

---

## 3. `settings.json` schema for hooks

### Locations and scope [HOOKS, "Hook locations"]

| Location | Scope | Shareable |
|---|---|---|
| `~/.claude/settings.json` | all your projects (user) | no, local to machine |
| `.claude/settings.json` | single project | yes, can be committed |
| `.claude/settings.local.json` | single project | no, gitignored |
| Managed policy settings | organization-wide | admin-controlled |
| Plugin `hooks/hooks.json` | when plugin enabled | bundled |
| Skill / subagent frontmatter | while invoked / running | in the file |

Hook entries **merge** across levels (user + project + local add, not replace).
Cloud sessions don't read local `~/.claude/settings.json`. Hooks from settings
also run inside subagents (input carries `agent_id`/`agent_type`).
`"disableAllHooks": true` disables hooks (managed hooks only by managed
settings). Inspect with `/hooks` in-session. [HOOKS; GUIDE]

### Structure

Three nesting levels: event → matcher group → handler(s) [HOOKS, "Configuration"].
Assembled from the documented fields (code blocks are stripped in text fetch,
so this is reconstructed from the field tables, not quoted verbatim):

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Skill",
        "hooks": [
          {
            "type": "command",
            "command": "skilllock",
            "args": ["hook", "pre-tool-use"],
            "timeout": 10,
            "onFailure": "block"
          }
        ]
      }
    ],
    "SessionStart": [
      {
        "matcher": "startup|resume|clear|compact",
        "hooks": [
          { "type": "command", "command": "skilllock hook session-start", "timeout": 10 }
        ]
      }
    ]
  }
}
```

### Matcher syntax [HOOKS, "Matcher patterns"]

The `matcher` filters when the group fires; what it matches depends on event
(tool name for PreToolUse; session-start source for SessionStart; etc.):

- `"*"`, `""`, or omitted → match all occurrences.
- Only letters/digits/`_`/`-`/spaces/`,`/`|` → exact string, or list of exact
  strings separated by `|` or `,` (optional spaces): `Bash`, `Edit|Write`,
  `Edit, Write`. (Note: `Bash` on PreToolUse/PermissionRequest also matches
  Monitor shell commands, with `allow`/`updatedInput` having no effect there.)
- Any other character → **unanchored JavaScript regex** (`RegExp.test`):
  `^Notebook`, `mcp__memory__.*`. Anchor with `^…$` for whole-string match.
  Exact-match trap: `mcp__memory` (no `.*`) is exact-match and matches nothing.

Optional per-handler `if` field narrows further using permission-rule syntax
against tool name + arguments, e.g. `"Bash(git *)"`, `"Edit(*.ts)"` — only
evaluated on PreToolUse/PostToolUse/PostToolUseFailure/PermissionRequest/
PermissionDenied/PreSkillShellCommand; a hook with `if` on other events
doesn't run. [HOOKS, "Hook handler fields"]

### Handler fields

Common to all handler types [HOOKS, "Common fields"]:

| Field | Required | Meaning |
|---|---|---|
| `type` | yes | `"command"` \| `"http"` \| `"mcp_tool"` \| `"prompt"` \| `"agent"` |
| `if` | no | permission-rule filter (above) |
| `timeout` | no | **seconds** before canceling |
| `statusMessage` | no | custom spinner message |
| `once` | no | remove after first success; only honored in skill frontmatter |

Command-hook fields: `command` (required), `args` (optional; presence =
**exec form**: spawn `command` directly with `args` as argv, no shell, path
placeholders substituted as plain strings — preferred when referencing
`${CLAUDE_PROJECT_DIR}` etc.), `async`, `asyncRewake`, `shell`
(`"bash"` default / `"powershell"`), `onFailure` (`"continue"`|`"block"`,
v2.1.295+). Without `args` = **shell form**: `sh -c` on macOS/Linux, Git Bash
on Windows (PowerShell if no Git Bash); quote placeholders. On Windows exec
form needs a real `.exe`, not `.cmd`/`.bat` shims. [HOOKS, "Command hook fields"]

Timeout defaults: `command`/`http`/`mcp_tool` **600s**, `prompt` 30s,
`agent` 60s; event overrides include UserPromptSubmit/Interrupt/
PreModelSwitch/PostModelSwitch 30s, MessageDisplay 10s, SessionEnd 1.5s
shared. Matching hooks run **in parallel**; identical handler defined in
multiple settings files runs once. Handlers run in the current directory with
Claude Code's environment. [HOOKS, "Timeouts", "Hook handler fields"]

---

## 4. The Skill tool and how skills load

### `tool_name` is `"Skill"` — but only on the model-invoked path

Official, verbatim in substance: "a `PreToolUse` hook matching the `Skill`
tool fires only when Claude calls the tool, but typing `/skillname` directly
bypasses `PreToolUse`. `UserPromptExpansion` fires on that direct path."
[HOOKS, "UserPromptExpansion"] The skills page likewise refers to "the Skill
tool" (denying it in `/permissions` disables all skills; `tool_used: Skill`
grader). [SKILLS]

So there are (at least) three distinct skill-loading paths, each with a
different hook surface:

1. **Claude invokes a skill** → `Skill` tool call → **PreToolUse with
   `tool_name: "Skill"` fires** and can `deny`/`ask`/`allow` it. This is the
   gate for model-initiated skill loading.
2. **User types `/skillname`** → bypasses PreToolUse entirely →
   **`UserPromptExpansion`** fires (matcher = command/skill name, matches on
   `command_name`; input also has `expansion_type: "slash_command"`,
   `command_args`, `command_source`, `prompt`). It can block via exit 2 or
   JSON `{"decision": "block", "reason": …}` in `hookSpecificOutput`-style
   top-level decision fields, or add `additionalContext`. A complete gate
   needs this event too. (Relatedly, UserPromptSubmit sees the typed
   `/deploy staging` line, not expanded content, and blocking there also
   prevents the skill's injected commands from running.)
3. **Injected shell commands** inside a loading skill (`` !`cmd` `` or
   ```` ```! ```` blocks) run while the skill loads and **PreToolUse does not
   fire for them**. Since **v2.1.332**, **`PreSkillShellCommand`** fires
   before each (matcher `Bash|PowerShell`; input: `tool_name`,
   `tool_input.command`, `tool_use_id`, `command_name`, `command_source`,
   `invoked_by`). Exit 2 or `permissionDecision: "deny"` blocks the command;
   **the skill still loads**, with `[not run: blocked by hook: <reason>]` in
   place of output. It can only block (ask/defer/updatedInput are treated as
   deny), must be non-async `command`/`http`/`mcp_tool`, must live in a
   settings file or plugin (not the skill's own frontmatter — first load and
   subagent/forked loads run without its frontmatter hooks), and should set
   `onFailure: "block"`. Earlier versions run injected commands with no hook.
   [HOOKS, "PreSkillShellCommand"]

### Not documented officially: `tool_input` shape for the Skill tool

The hooks reference's PreToolUse `tool_input` tables cover Bash, PowerShell,
Write, Edit, Read, Glob, Grep, WebFetch, WebSearch, Agent, AskUserQuestion,
ExitPlanMode — **no Skill-tool `tool_input` schema is documented there** in the
fetched reference. Community/plugin examples read `tool_input.skill` (the skill
name, e.g. `plugin-name:skill-name`), but that is **not confirmed by the
official pages fetched** and should be verified empirically (log stdin from a
matcher-`Skill` hook) before depending on field names such as `skill`/`args`.

### How skills load (progressive disclosure), and the Read question

"In a regular session, skill descriptions are loaded into context so Claude
knows what's available, but full skill content only loads when invoked."
[SKILLS] A skill's body "loads only when it's used"; the `description`
(+ `when_to_use`, combined truncated at 1,536 chars in the listing) is what
Claude matches against. [SKILLS]

Consequence: **skill loading is not a `Read` tool call on `SKILL.md`.** Nothing
in the official hooks/skills pages describes the body being fetched via the
`Read` tool, so a PreToolUse hook matching `Read` will only catch an explicit
`Read` tool call whose `tool_input.file_path` points at a `SKILL.md` (e.g.
Claude inspecting the file) — it will not gate skill invocation/expansion.
Gate on `Skill` (PreToolUse) + `UserPromptExpansion` (+ `PreSkillShellCommand`
for injected commands) instead. Descriptions being in context from session
start also means a tampered `description` can influence invocation before any
tool hook fires; SessionStart is the earliest hook surface for warning about
that (next point).

### SessionStart `additionalContext`

Yes — SessionStart can inject context before the first prompt, either as
plain-text stdout or JSON `hookSpecificOutput.additionalContext` (see §2),
wrapped as a system reminder, capped at 10,000 chars. It **cannot block** the
session or prevent skills from being listed/loaded; it can only warn/inform
Claude (and, via `systemMessage`, the user). `reloadSkills: true` forces a
re-scan of skill dirs after SessionStart hooks. [HOOKS]

Skill-frontmatter hooks note: hooks declared in a skill's own frontmatter
"don't run before you or Claude invoke the skill" — they cannot gate their own
loading. [HOOKS, "Hooks in skills and agents"]

---

## 5. Skill directories

Confirmed [SKILLS, "Choose where skills load"]:

| Location | Path | Loads in |
|---|---|---|
| Personal (global) | `~/.claude/skills/<skill-name>/SKILL.md` | all your projects on this machine (not Cowork/cloud) |
| Project | `.claude/skills/<skill-name>/SKILL.md` | sessions in this repository; commit to share |
| Nested | `<subdir>/.claude/skills/<skill-name>/SKILL.md` | sessions in/below `<subdir>` |
| Additional dir | `.claude/skills/…` in a `--add-dir` directory | that session |
| Plugin | `<plugin>/skills/<skill-name>/SKILL.md` | where plugin enabled, as `/plugin-name:skill-name` |
| Enterprise | `.claude/skills/…` in managed-settings dir | org-deployed machines |
| claude.ai account | synced skills (`~/.claude/skills/synced/` is reserved for these) | signed-in sessions |

Name conflicts: enterprise > personal > project; plugin skills are namespaced.
Skill folders may be symlinks (enterprise/personal/project). Directory name
(or frontmatter `name`) becomes the `/command`. Skill dirs are watched live —
edits take effect in-session without restart (per skills page). The hooks
reference independently confirms `~/.claude/skills/` and `.claude/skills/` as
the dirs a SessionStart hook might write into. [HOOKS, reloadSkills]

---

## 6. Environment variables passed to hooks

- **`CLAUDE_PROJECT_DIR`** — yes. Both a `${CLAUDE_PROJECT_DIR}` placeholder
  substituted into hook `command`/`args` and an environment variable the hook
  script can read. Value: "the directory the session started in" (the worktree
  if started with `--worktree`; unchanged if Claude enters a worktree
  mid-session — use stdin `cwd` for where Claude currently is; v2.1.345+ `/cd`
  nuance for hooks defined only in the new directory's settings). Also set for
  stdio MCP servers and plugin LSP servers. [HOOKS, "Reference scripts by path",
  "Exec form and shell form"]
- **`CLAUDE_ENV_FILE`** — only for **SessionStart, Setup, CwdChanged,
  FileChanged** hooks (not other events, not PowerShell hooks): path to a file;
  append `export NAME=value` lines to persist env vars into later Bash
  commands. [HOOKS, "Persist environment variables"]
- **`CLAUDE_PLUGIN_ROOT` / `CLAUDE_PLUGIN_DATA`** — plugin hooks: install dir /
  persistent data dir, as placeholders and env vars; plugin options as
  `$CLAUDE_PLUGIN_OPTION_<KEY>` in shell form. [HOOKS]
- **`CLAUDE_CODE_REMOTE`** — `"true"` in remote web environments, unset in
  local CLI. **`CLAUDE_CODE_BRIDGE_SESSION_ID`** — Remote Control session ID
  while connected (v2.1.199+). **`$CLAUDE_EFFORT`** — same level as stdin
  `effort.level`. [HOOKS, handler fields / common input fields]
- **Inheritance**: hook processes inherit the parent (Claude Code) environment
  and run in the current directory, with removals: `OTEL_*` exporter vars,
  `CLAUDE_CODE_OAUTH_TOKEN` (some official plugins get it as
  `ANTHROPIC_AUTH_TOKEN`), subprocess-env-scrub vars when
  `CLAUDE_CODE_SUBPROCESS_ENV_SCRUB=1`, and Anthropic credentials in HIPAA
  configurations. No session-id/project env var beyond the above is documented
  — session/project identity should come from stdin (`session_id`, `cwd`) and
  `CLAUDE_PROJECT_DIR`. [HOOKS, "Environment variables a hook inherits"]

---

## Implications for a SkillLock-style gate (summary)

1. Model-invoked skills: `PreToolUse` matcher `Skill` → exit 0 + JSON
   `permissionDecision: "deny"` (reason shown to Claude), or exit 2 + stderr.
   Verify `tool_input` field names empirically — undocumented officially.
2. User-typed `/skill`: also register `UserPromptExpansion` (matcher = skill
   names or empty for all) → exit 2 / `decision: "block"`. PreToolUse alone
   has this bypass.
3. Injected `` !`cmd` `` in skills: also register `PreSkillShellCommand`
   (matcher `Bash|PowerShell`, v2.1.332+) — blocks the command, not the load.
4. Fail-closed: `"onFailure": "block"` + short explicit `timeout` (default
   600s, and timeout/crash otherwise fail open). Note `onFailure` needs
   v2.1.295+; older versions fail open on hook errors.
5. SessionStart cannot block; use it only to warn via `additionalContext` /
   `systemMessage` (e.g. lockfile drift, tampered descriptions already in
   context) and optionally `reloadSkills`.
6. Install surface: `~/.claude/settings.json` (all projects) and/or project
   `.claude/settings.json` (committable); entries merge. Skill dirs to verify:
   `~/.claude/skills/*/SKILL.md` and `.claude/skills/*/SKILL.md` (plus nested,
   `--add-dir`, plugin, enterprise, synced if in scope).
7. Prefer exec form (`command` + `args`) with `${CLAUDE_PROJECT_DIR}` /
   absolute binary path to avoid shell quoting; read `cwd`/`session_id` from
   stdin, project root from `CLAUDE_PROJECT_DIR`.
