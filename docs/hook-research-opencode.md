# OpenCode plugin + skills protocol — hook research

Researched 2026-12-22 (IST) from official OpenCode docs only
(opencode.ai; Bun docs for the Bun shell API). Every claim below cites its
source URL. Where the official docs do not state something, that is said
explicitly instead of guessed.

## ⚠️ Read this first: there are two incompatible plugin APIs (V1 vs V2)

The questions as posed (`.opencode/plugins/*.ts`, `Plugin` type, async
function returning a hooks object, `"tool.execute.before"`, Bun `$`,
`permission.skill` pattern map) describe **OpenCode V1**, documented at
<https://opencode.ai/v1/docs/plugins/>.

Current OpenCode is **V2** (docs at <https://opencode.ai/docs/…>), and the
plugin API broke:

> "Plugin configuration can be normalized automatically, but plugin
> implementation code must be ported. V1 plugin functions return one object
> containing tools and hooks. A V2 plugin default-exports a definition with
> an `id` and `setup(ctx)`; `setup` registers hooks, transforms, tools, and
> subscriptions through the context."
> — <https://opencode.ai/docs/build/plugins/migrate-v1>

Consequences that matter for a SkillLock hook:

- A V1-style plugin file will **not** register hooks under V2, and vice versa.
- One package entrypoint *can* support both: default-export one object with a
  V1 `server()` function (returning V1 hooks) plus a V2 `setup()` from
  `Plugin.define({ id, setup })`. "V1 calls `server()` and uses the returned
  hooks. V2 reads the default export's `id` and `setup()` … ignoring
  `server()`." Caveat: "The V1 object form is supported in OpenCode
  `1.18.29`. Older V1 releases may expect function exports instead."
  — <https://opencode.ai/docs/build/plugins/server>
- Skills discovery and the `skill` tool name survived the V1→V2 break;
  skill *permission config shape* and the skill tool's argument name changed
  (see §3).

Each section below answers for V1 first (as asked), then V2.

---

## 1. Plugins: locations, export format, `tool.execute.before`, throwing

### Locations

**V1** — two ways to load:

- Local files: `.opencode/plugins/` (project-level) and
  `~/.config/opencode/plugins/` (global); "Files in these directories are
  automatically loaded at startup."
- npm packages listed in the `plugin` array in `opencode.json`
  (e.g. `"plugin": ["opencode-helicone-session", "@my-org/custom-plugin"]`),
  installed automatically using Bun at startup, cached in
  `~/.cache/opencode/node_modules/`.
- Load order (all hooks run in sequence): 1. global config
  (`~/.config/opencode/opencode.json`), 2. project config (`opencode.json`),
  3. global plugin directory, 4. project plugin directory.

Source: <https://opencode.ai/v1/docs/plugins/>

**V2** — same directories, plus package directories:

- "OpenCode also loads direct `.ts` and `.js` files and immediate plugin
  package directories from every discovered `.opencode/plugins/` directory"
  (e.g. `.opencode/plugins/concise.ts`, `.opencode/plugins/acme-package/`).
- "Global plugins use the same discovery layout under the OpenCode config
  directory: `~/.config/opencode/plugins/`".
- Config key renamed `plugin` → `plugins`; entries are package names
  (optionally versioned/scoped), local **directories** ("Configured local
  paths must be directories. A path to a single file is skipped"), or
  `{ "package": …, "options": { … } }` objects. A `plugins/` directory beside
  a project-root `opencode.json(c)` is *not* auto-discovered.
- V2 also discovers the legacy `.opencode/plugin/` directory, but "use
  `.opencode/plugins/` for V2 files".

Sources: <https://opencode.ai/docs/plugins>,
<https://opencode.ai/docs/build/plugins/migrate-v1>

### Export format

**V1** — "A plugin is a JavaScript/TypeScript module that exports one or more
plugin functions. Each function receives a context object and returns a hooks
object." Context: `project`, `directory` (cwd), `worktree` (git worktree
path), `client` (OpenCode SDK client), `$` (Bun's shell API). TypeScript:

```ts
import type { Plugin } from "@opencode-ai/plugin"

export const MyPlugin: Plugin = async ({ project, client, $, directory, worktree }) => {
  return {
    // Type-safe hook implementations
  }
}
```

Source: <https://opencode.ai/v1/docs/plugins/>

**V2** — default export, different package, no returned hooks object:

```ts
import { Plugin } from "@opencode/plugin"

export default Plugin.define({
  id: "example",
  async setup(ctx) {
    await ctx.storage.set("loaded", true)
  },
})
```

"`setup` runs when the plugin loads. It may return a cleanup function that
runs when the plugin unloads." Every V2 plugin needs a stable `id` (scopes
plugin storage; identifies it in status/diagnostics). The context is both the
server client and the plugin API, grouped by domain (`ctx.tool`,
`ctx.session`, `ctx.event`, `ctx.location.directory`,
`ctx.location.project`, `ctx.options`, …). There is no `client` property and
no `$` (see §2).

Sources: <https://opencode.ai/docs/build/plugins>,
<https://opencode.ai/docs/build/plugins/server>,
<https://opencode.ai/docs/build/plugins/migrate-v1>

### `tool.execute.before` signature

**V1** — a string-keyed hook in the returned object, `(input, output) => …`.
The official V1 page demonstrates `input.tool` and mutable `output.args`
(including rewriting `output.args.command` for `bash`, and reading
`output.args.filePath` for `read`):

```ts
export const MyPlugin = async (ctx) => {
  return {
    "tool.execute.before": async (input, output) => {
      if (input.tool === "bash") {
        output.args.command = escape(output.args.command)
      }
    },
  }
}
```

The full typed signature — `input: { tool: string; sessionID: string;
callID: string }`, `output: { args: any }` — comes from the `Hooks`
interface in the `@opencode-ai/plugin` package; the V1 docs page itself does
not enumerate `sessionID`/`callID`, it only shows `input.tool` /
`output.args` in examples. So: the signature as posed in the task
(`input: tool, sessionID, callID; output: args`) is the package type, but
cite the package types, not the docs page, for `sessionID`/`callID`.

Source: <https://opencode.ai/v1/docs/plugins/>

**V2** — registered imperatively, one mutable event object instead of
`input`/`output`:

```ts
await ctx.tool.hook("execute.before", (event) => {
  const input = event.input as { filePath?: string }
  if (event.tool === "read" && input.filePath?.includes(".env")) {
    throw new Error("Do not read .env files")
  }
})
```

"V1 returns hooks by string key. V2 registers each hook on the domain that
owns the operation. The callback receives one mutable event instead of
separate `input` and `output` objects." The server reference types the hook
as `hook(name, callback: (event) => Promise<void> | void)` with
`"execute.before": ToolExecuteBefore` and describes it as "Inspect or
replace tool input before execution" (`event.tool`, `event.input`). Note the
reference page does not expand the `ToolExecuteBefore` fields beyond
`tool`/`input` in its examples — do not assume V1's `sessionID`/`callID`
field names carry over without checking the `@opencode/plugin` types for the
target release.

Sources: <https://opencode.ai/docs/build/plugins/migrate-v1>,
<https://opencode.ai/docs/build/plugins/server>

### Does throwing block tool execution? Exact semantics

**Yes, in both versions** — this is the documented blocking mechanism; the
official example is titled "Prevent opencode from reading `.env` files" and
its entire implementation is:

```ts
"tool.execute.before": async (input, output) => {
  if (input.tool === "read" && output.args.filePath.includes(".env")) {
    throw new Error("Do not read .env files")
  }
}
```

The V2 migration guide ports the identical example to
`ctx.tool.hook("execute.before", …)` with the same `throw`. So throwing (or
returning a rejected promise from the async hook) in the before-hook
prevents that tool call from executing; the error is the refusal reason
surfaced for the call. Mutating `output.args` (V1) / `event.input` (V2)
instead rewrites the call and lets it run.

Precision caveats the docs do **not** spell out, so verify empirically
before relying on them: whether the thrown message is shown verbatim to the
model, whether later plugins' before-hooks still run after one throws, and
ordering relative to permission prompts. What *is* documented: all plugins'
hooks run in sequence (V1 load order above; V2: "Multiple plugins can
register the same hook. OpenCode runs them in plugin order, so later hooks
see changes made by earlier hooks" —
<https://opencode.ai/docs/build/plugins/server>).

Sources: <https://opencode.ai/v1/docs/plugins/>,
<https://opencode.ai/docs/build/plugins/migrate-v1>

**SkillLock implication:** intercepting skill loads = before-hook filtered
on `input.tool === "skill"` (V1) / `event.tool === "skill"` (V2), reading
the skill name/id from the args (see §3 for the argument name per version),
running verification, and throwing to refuse the load.

---

## 2. Shell execution inside a plugin

### V1: Bun `$` from the plugin context

`$` is "Bun's shell API for executing commands", destructured from the plugin
context. Official example (notification plugin):

```ts
export const NotificationPlugin = async ({ project, client, $, directory, worktree }) => {
  return {
    event: async ({ event }) => {
      if (event.type === "session.idle") {
        await $`osascript -e 'display notification "Session completed!" with title "opencode"'`
      }
    },
  }
}
```

Source: <https://opencode.ai/v1/docs/plugins/>

Bun shell semantics (official Bun docs, linked from the OpenCode page):
`$` is a template-literal tag; interpolated strings are escaped by default
("Bun Shell escapes all strings by default, preventing shell injection
attacks"); `.quiet()` suppresses stdout echo; `.text()` reads stdout as
text; **by default a non-zero exit code throws** (`ShellError` with
`exitCode`); `.nothrow()` disables throwing so you check
`result.exitCode` yourself; awaiting returns stdout/stderr as `Buffer`s.
It does not invoke a system shell — it is a bash-like reimplementation in
the Bun process, reading commands from `PATH`.

Source: <https://bun.com/docs/runtime/shell>

For a verifier subprocess this means: `` await $`skilllock verify ${dir}` ``
throws on refusal (non-zero exit) — which, uncaught inside
`tool.execute.before`, itself blocks the tool call (§1). Use `.nothrow()` +
explicit `exitCode` check when you want to throw your own, clearer error.

### `child_process` alternative

- **V2 explicitly removes `$`:** the migration table maps
  "`$` Bun shell helper" → "import and manage the process API your plugin
  uses". So in V2, `import { spawn } from "node:child_process"` (or
  `execFile`) is the sanctioned route; there is no context-provided shell.
  — <https://opencode.ai/docs/build/plugins/migrate-v1>
- **V1:** the docs neither provide nor forbid `node:child_process`; plugins
  are ordinary JS/TS modules and can import external packages (add a
  `package.json` in the config directory; OpenCode runs `bun install` at
  startup — <https://opencode.ai/v1/docs/plugins/>). Using
  `node:child_process` in V1 is therefore an inference from "ordinary
  module", not a documented guarantee — `$` is the documented path there.

Either way, prefer argument-array spawning (`spawn(cmd, [args])` /
`execFile`) or `$` interpolation over string-concatenated shell commands, so
skill names/paths can never inject shell syntax.

---

## 3. Skills: discovery, tool name, permission config

### Discovery directories — yes, all six, in both versions

**V1** searches, per skill `<name>/SKILL.md`:

- Project: `.opencode/skills/<name>/SKILL.md`,
  `.claude/skills/<name>/SKILL.md`, `.agents/skills/<name>/SKILL.md`
- Global: `~/.config/opencode/skills/<name>/SKILL.md`,
  `~/.claude/skills/<name>/SKILL.md`, `~/.agents/skills/<name>/SKILL.md`

"For project-local paths, OpenCode walks up from your current working
directory until it reaches the git worktree." Frontmatter: `name` (required,
1–64 chars, lowercase alphanumeric + single hyphens, must match the
directory name) and `description` (required, 1–1024 chars); `license`,
`compatibility`, `metadata` optional; unknown fields ignored.

Source: <https://opencode.ai/v1/docs/skills/>

**V2** — same six sources (global `~/.config/opencode/skills`, global
compatibility `~/.claude/skills` + `~/.agents/skills`, project
`.opencode/skills`, project compatibility `.claude/skills` +
`.agents/skills`), but project search walks "from the current directory to
the filesystem root and includes matching directories at every level".
Differences that matter:

- Extra sources via a `skills` array in `opencode.json(c)`: local dirs
  (relative/`~/`/absolute) or HTTP catalogs; arrays from all config files
  combine.
- Flat form allowed: `skills/review.md` at the source root, or nested
  `SKILL.md` in grouping dirs (`skills/teams/release/SKILL.md`); a directory
  containing `SKILL.md` is one skill and is not searched deeper; search
  stops six directories below the source root.
- **The file path determines the skill ID; frontmatter `name` is only a
  display label** (`skills/teams/release/SKILL.md` → ID `release`). IDs are
  exact and case-sensitive; duplicate IDs resolve by source precedence
  (built-in < `.claude/skills` < `.agents/skills` <
  `~/.config/opencode/skills` < project `.opencode/skills` < explicit
  `skills` config entries; later wins).
- All frontmatter optional at runtime; no `description` ⇒ not advertised to
  the model. `metadata.opencode/autoinvoke: false` (or
  `disable-model-invocation: true`) hides it from the model's list but it
  stays loadable explicitly by ID / `@skill-id` mention.

Source: <https://opencode.ai/docs/skills>

### Skill tool name and argument

Tool name is **`skill`** in both versions ("loaded on-demand via the native
`skill` tool"). The argument name changed:

- V1: `skill({ name: "git-release" })` — available skills are listed in the
  tool description as `<available_skills>` with name + description.
  — <https://opencode.ai/v1/docs/skills/>
- V2: tool input `{ "id": "git-release" }`; OpenCode then selects the
  current definition for that ID, checks the agent's `skill` permission,
  adds the Markdown body (without frontmatter) to the conversation, and
  provides the base directory + up to ten supporting file paths.
  — <https://opencode.ai/docs/skills>

**SkillLock implication:** a before-hook must read `output.args.name` (V1)
vs `event.input.id` (V2). Supporting files are *not* auto-loaded — the agent
reads them afterwards with ordinary file tools, so verifying only at
`skill`-tool time does not cover later reads of files inside the skill dir.

### Permission config for skills

**V1** — pattern map under `permission.skill` in `opencode.json`:

```json
{
  "permission": {
    "skill": {
      "*": "allow",
      "pr-review": "allow",
      "internal-*": "deny",
      "experimental-*": "ask"
    }
  }
}
```

`allow` = loads immediately; `deny` = hidden from agent, access rejected;
`ask` = user prompted before loading. Patterns are simple wildcards (`*` =
zero or more of any character, `?` = exactly one, everything else literal)
matched against the skill name; **last matching rule wins** (put `"*"`
first). Per-agent overrides: `agent.<name>.permission.skill` in
`opencode.json`, or `permission.skill` in a custom agent's frontmatter;
`tools: { skill: false }` disables skills for an agent entirely (the
`<available_skills>` section is omitted). Defaults are permissive: most
permissions default to `allow` (only `doom_loop` and `external_directory`
default to `ask`).

Sources: <https://opencode.ai/v1/docs/skills/>,
<https://opencode.ai/v1/docs/permissions/>

**V2** — ordered rule array, action `skill`, resource = skill ID:

```jsonc
{
  "permissions": [
    { "action": "skill", "resource": "*", "effect": "allow" },
    { "action": "skill", "resource": "internal-*", "effect": "deny" },
    { "action": "skill", "resource": "experimental-*", "effect": "ask" }
  ]
}
```

`allow` = advertised and loads without approval; `ask` = advertised, asks
before loading; `deny` = hidden from the model and loading rejected. Rules
run in order, last match wins; per-agent rules go under
`agents.<id>.permissions` (appended after global rules). If no rule matches
at all, V2 falls back to `ask` (per the permissions guide — note this is
the generic fallback; built-in defaults still apply underneath).

Sources: <https://opencode.ai/docs/skills>,
<https://opencode.ai/docs/permissions>

---

## 4. Session events: `session.created`, blocking session start

### V1

`session.created` exists, as one of the event types delivered to the
returned `event` hook: `event: async ({ event }) => { if (event.type ===
"session.idle") … }`. Session events: `session.created`,
`session.compacted`, `session.deleted`, `session.diff`, `session.error`,
`session.idle`, `session.status`, `session.updated`. (Tool events
`tool.execute.before`/`tool.execute.after` are also listed there, but the
blocking form is the dedicated hook in §1.)

Source: <https://opencode.ai/v1/docs/plugins/>

**Can a plugin block session start? No documented way.** `session.created`
is a notification that a session *was created* — the docs present the
`event` hook for reacting (e.g. notifications), with no veto/throw
semantics, and no "session start" hook that runs before creation. The
earliest hard gate a V1 plugin has is `tool.execute.before` on the first
tool call (plus permission config). Do not rely on throwing inside `event`
to prevent a session; that behaviour is undocumented.

### V2

The `event` hook becomes an async subscription:
`for await (const event of ctx.event.subscribe({ signal }))`, optionally
filtered with `{ types: [...] }`; plugins never receive `server.connected`.
It is a public event *stream* — observe-only, no veto.
— <https://opencode.ai/docs/build/plugins/migrate-v1>,
<https://opencode.ai/docs/build/plugins/server>

Session-domain hooks (`ctx.session.hook`) intercept live operations, but
none is a session-creation veto:

- `prompt` — runs before attachment/skill resolution and durable inbox
  admission; receives a mutable draft. "Prompt hooks transform input and do
  not expose a typed rejection API", though "If preparation fails or is
  interrupted, OpenCode does not admit the prompt." This is the closest
  thing to a start gate: it can refuse *prompt admission*, not session
  creation, and throwing there is failure-of-preparation, not a typed
  rejection.
- `fork` — "runs after OpenCode copies the history and before the fork call
  returns" (after the new session exists).
- `context` / `compaction` / `generate` / `title` — before model dispatch;
  `model.request`, `http.request`/`http.response`, `retry`, etc.

Source: <https://opencode.ai/docs/build/plugins/server>

**Conclusion for both versions:** a plugin cannot block session start.
Enforce at skill-load time (`tool.execute.before` on the `skill` tool,
§1/§3) and/or via `deny` permission rules; use `session.created` (V1) /
event subscription (V2) only for observation, warm-up verification, or
warnings.

---

## 5. Config files: `opencode.json` relevant bits

Schema for both: `"$schema": "https://opencode.ai/config.json"` — "Use the
schema as the source of truth for available fields, accepted values, and
nested configuration shapes." JSON and JSONC both supported (`.jsonc` for
comments/trailing commas). — <https://opencode.ai/docs/config>

### Locations / precedence

- Global: `~/.config/opencode/opencode.json(c)`.
- Project: `./opencode.json(c)` or `./.opencode/opencode.json(c)`.
- V2 search: from cwd to filesystem root, merging direct `opencode.json(c)`
  files farthest→closest, then `.opencode/`-directory files in the same
  order (every `.opencode` config overrides every direct config). Managed
  system config (`/etc/opencode` on Linux) has highest precedence and also
  loads `agents/`, `commands/`, `skills/`, `plugins/` machine-wide.
- V1 plugin load order across global/project config + plugin dirs: see §1.

Sources: <https://opencode.ai/docs/config>,
<https://opencode.ai/v1/docs/plugins/>

### Keys that matter here (V1 → V2 renames)

| Purpose | V1 | V2 |
|---|---|---|
| Load npm/local plugins | `"plugin": ["pkg", ["./local.ts", {opts}]]` | `"plugins": ["pkg", { "package": "./local", "options": {…} }]` (local paths must be directories) |
| Skill permissions | `"permission": { "skill": { "*": "allow", "internal-*": "deny" } }` | `"permissions": [{ "action": "skill", "resource": "internal-*", "effect": "deny" }]` |
| Per-agent overrides | `"agent": { "plan": { "permission": {…} } }` | `"agents": { "plan": { "permissions": […] } }` |
| Extra skill sources | — (discovery dirs only) | `"skills": ["./team-skills", "https://…/"]` |
| Hard policy (managed) | — | `"policies": [{ "action": "skill.use", "resource": "*:*", "effect": "deny" }]` |

V1 examples: <https://opencode.ai/v1/docs/plugins/>,
<https://opencode.ai/v1/docs/skills/>,
<https://opencode.ai/v1/docs/permissions/>.
V2 examples: <https://opencode.ai/docs/config>,
<https://opencode.ai/docs/plugins>, <https://opencode.ai/docs/skills>,
<https://opencode.ai/docs/build/plugins/migrate-v1>.
(V2 still normalizes some V1 config automatically — "Plugin configuration
can be normalized automatically, but plugin implementation code must be
ported" — but do not mix V1/V2 shapes in one file and expect the plugin
*code* to port itself.)

Other relevant V2 config: `"shell"` (shell used by terminal/shell tools),
`"model"` (`provider/model`), `"default_agent"`, `{env:VAR}` / `{file:path}`
substitution inside strings. — <https://opencode.ai/docs/config>

---

## Bottom line for a SkillLock OpenCode hook

1. Ship **both** APIs from one entrypoint if V1 users matter: V1
   `server()` returning `{ "tool.execute.before": … }` + V2
   `Plugin.define({ id, setup })` registering
   `ctx.tool.hook("execute.before", …)`; test against the oldest V1 you
   support (object form needs ≥ 1.18.29) and current V2.
   (<https://opencode.ai/docs/build/plugins/server>)
2. Filter on tool name `skill`; read `args.name` (V1) / `input.id` (V2);
   resolve the ID to a skill directory across all six discovery sources
   (mind V2 precedence + path-derived IDs), verify, and **throw** to refuse
   the load. Throwing is the documented block mechanism in both versions.
3. Run the verifier via Bun `$` (V1, `.nothrow()` + `exitCode`) or
   `node:child_process` `spawn`/`execFile` with an argv array (V2's
   sanctioned route; also fine in V1 as an ordinary import).
4. There is **no session-start veto** in either version; `session.created`
   / event subscription is observe-only. Gate at skill-load time, and
   optionally belt-and-brace with `deny` skill permission rules.
5. Remember the gap: after a skill loads, its supporting files are read via
   ordinary `read`/`bash` tool calls — a `skill`-only hook does not verify
   those later reads.

## Sources

- V1 plugins: <https://opencode.ai/v1/docs/plugins/>
- V1 skills: <https://opencode.ai/v1/docs/skills/>
- V1 permissions: <https://opencode.ai/v1/docs/permissions/>
- V2 building plugins: <https://opencode.ai/docs/build/plugins>
- V2 server plugins: <https://opencode.ai/docs/build/plugins/server>
- V2 migrate plugins from V1: <https://opencode.ai/docs/build/plugins/migrate-v1>
- V2 configure plugins: <https://opencode.ai/docs/plugins>
- V2 skills: <https://opencode.ai/docs/skills>
- V2 permissions: <https://opencode.ai/docs/permissions>
- V2 config: <https://opencode.ai/docs/config>
- Bun shell API: <https://bun.com/docs/runtime/shell>
