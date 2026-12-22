//! Native harness integration: `skilllock hook <harness>` (runtime gate)
//! and `skilllock integrate <harness>` (config scaffolding).
//!
//! Protocol facts verified against official docs 2026-12-22; see
//! docs/hook-research.md. The load-bearing ones:
//! - Claude Code / Codex PreToolUse: exit 1 fails OPEN. Blocking needs
//!   exit 2 (stderr = reason) and/or JSON permissionDecision "deny".
//!   We emit both, so either mechanism alone still blocks.
//! - SessionStart cannot block in either harness; it can only warn via
//!   additionalContext. The hard gate is PreToolUse (+ Claude's
//!   UserPromptExpansion for user-typed /skill, PreSkillShellCommand
//!   for injected shell commands).
//! - OpenCode: a plugin's tool.execute.before throwing blocks the call.
//!   `skilllock hook opencode` is the subprocess that plugin calls:
//!   exit 0 allow, exit 2 + JSON on stdout block.

use crate::commands::{clean, home_dir, verify_issues_mode, Issue, Opts};
use crate::lockfile::write_atomic;
use crate::permissions::risk_rank;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const HARNESSES: &[&str] = &["claude-code", "codex", "opencode"];

fn harness_arg(opts: &Opts, cmd: &str) -> Result<String, String> {
    let h = opts
        .args
        .first()
        .ok_or_else(|| format!("usage: skilllock {cmd} <claude-code|codex|opencode>"))?;
    if HARNESSES.contains(&h.as_str()) {
        Ok(h.clone())
    } else {
        Err(format!(
            "unknown harness {h:?}; expected claude-code, codex, or opencode"
        ))
    }
}

struct Payload {
    event: String,
    cwd: Option<PathBuf>,
    tool: String,
    command: String,
    file_path: String,
}

/// SkillLock subcommands that mutate trust state. An agent must never
/// run these itself: live OpenCode test (2026-12-22) showed a model,
/// blocked from loading a tampered skill, running
/// `skilllock update --yes` via bash to re-pin the tampered skill and
/// approve its own change. Re-pinning is a human decision.
const MUTATING_SUBCOMMANDS: &[&str] = &[
    "update",
    "lock",
    "init",
    "revoke",
    "sign",
    "keygen",
    "integrate",
];

/// Best-effort detection of a shell command invoking a mutating
/// SkillLock subcommand, through paths (`/opt/sl/skilllock update`),
/// wrappers (`env X=1 skilllock …`, `sudo skilllock …`,
/// `sh -c 'skilllock update --yes'`), chaining (`cd x && skilllock
/// lock`), and `skilllock.exe`. Read-only subcommands (verify, list,
/// audit, doctor, check-signature, hook) are allowed. Heuristic
/// limit: a renamed/copied binary or an interpreter one-liner that
/// constructs the invocation dynamically is not detected — this
/// closes the direct self-approval path, it is not a sandbox.
pub fn mutating_skilllock_command(command: &str) -> Option<String> {
    let lower = command.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut search_from = 0;
    while let Some(rel) = lower[search_from..].find("skilllock") {
        let start = search_from + rel;
        let mut end = start + "skilllock".len();
        if lower[end..].starts_with(".exe") {
            end += 4;
        }
        // The binary name must be a whole path component: preceded by
        // start, whitespace, a separator/quote, or a path slash; and
        // followed by whitespace, a separator/quote, or end. This
        // rejects e.g. `myskilllock`, `skilllock.lock`, and
        // `skilllock-notes`.
        let before_ok = start == 0
            || matches!(
                bytes[start - 1],
                b' ' | b'\t'
                    | b'\n'
                    | b';'
                    | b'&'
                    | b'|'
                    | b'('
                    | b')'
                    | b'\''
                    | b'"'
                    | b'`'
                    | b'/'
                    | b'\\'
                    | b'='
            );
        let after_ok = end >= bytes.len()
            || matches!(
                bytes[end],
                b' ' | b'\t' | b'\n' | b';' | b'&' | b'|' | b')' | b'\'' | b'"' | b'`'
            );
        if before_ok && after_ok {
            // First non-flag token after the binary is the subcommand.
            let rest = &lower[end..];
            for token in rest.split(|c: char| {
                c.is_whitespace() || matches!(c, ';' | '&' | '|' | ')' | '\'' | '"' | '`')
            }) {
                if token.is_empty() || token.starts_with('-') {
                    continue;
                }
                if MUTATING_SUBCOMMANDS.contains(&token) {
                    return Some(token.to_string());
                }
                break;
            }
        }
        search_from = end;
    }
    None
}

/// Files whose contents are the trust decision itself. Agent write
/// tools must not edit them directly (that is re-pinning by hand).
fn is_trust_file(path: &str) -> bool {
    let normalised = path.replace('\\', "/").to_ascii_lowercase();
    let base = normalised.rsplit('/').next().unwrap_or("");
    matches!(
        base,
        "skilllock.lock" | "skilllock.lock.sig" | "skilllock.pub" | "skilllock.key"
    ) || normalised.ends_with(".opencode/plugins/skilllock.ts")
}

fn is_shell_tool(tool: &str) -> bool {
    matches!(
        tool.to_ascii_lowercase().as_str(),
        "bash" | "shell" | "powershell" | "exec" | "run_command" | "terminal"
    )
}

fn is_write_tool(tool: &str) -> bool {
    matches!(
        tool.to_ascii_lowercase().as_str(),
        "edit" | "write" | "multiedit" | "notebookedit" | "patch" | "apply_patch"
    )
}

/// Read the hook JSON payload from stdin, bounded. A malformed payload
/// never skips verification: we fall back to verifying from the process
/// cwd, because failing open on garbage input is the loophole this
/// command exists to close.
fn read_payload() -> Payload {
    let mut buf = Vec::new();
    let _ = std::io::stdin()
        .lock()
        .take(1_048_576)
        .read_to_end(&mut buf);
    let value: serde_json::Value = serde_json::from_slice(&buf).unwrap_or(serde_json::Value::Null);
    let input = value.get("tool_input");
    let command = match input.and_then(|i| i.get("command")) {
        Some(serde_json::Value::String(s)) => s.clone(),
        // Codex may pass argv-style command arrays.
        Some(serde_json::Value::Array(parts)) => parts
            .iter()
            .filter_map(|p| p.as_str())
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    };
    Payload {
        event: value
            .get("hook_event_name")
            .and_then(|v| v.as_str())
            .unwrap_or("PreToolUse")
            .to_string(),
        cwd: value
            .get("cwd")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from),
        tool: value
            .get("tool_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        command,
        file_path: input
            .and_then(|i| {
                i.get("file_path")
                    .or_else(|| i.get("filePath"))
                    .or_else(|| i.get("path"))
            })
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    }
}

/// Collect every reason to block: project verification, global
/// verification (unless --project-only), and the optional audit
/// threshold. Any error is a block reason, never a pass.
fn block_reasons(opts: &Opts) -> Vec<String> {
    let mut reasons = Vec::new();
    match verify_issues_mode(opts, opts.fail_on.is_some()) {
        Ok((issues, skills, _warnings, _locked)) => {
            for issue in &issues {
                reasons.push(format_issue(issue));
            }
            if let Some(fail_on) = &opts.fail_on {
                if matches!(fail_on.as_str(), "low" | "medium" | "high" | "critical") {
                    let threshold = risk_rank(fail_on);
                    for s in &skills {
                        if risk_rank(&s.permissions.risk) >= threshold {
                            reasons.push(format!(
                                "[audit] {} grades {} risk (threshold {fail_on})",
                                s.name, s.permissions.risk
                            ));
                        }
                    }
                } else {
                    reasons.push(format!(
                        "[config] --fail-on must be low|medium|high|critical, got {fail_on:?}"
                    ));
                }
            }
        }
        Err(e) => reasons.push(format!("[verify] {e}")),
    }
    if !opts.project_only && !opts.global {
        reasons.extend(global_block_reasons());
    }
    reasons
}

/// User-global skills load in every project. If any exist they must be
/// pinned by ~/.skilllock/skilllock.lock and verify clean, or the hook
/// blocks — otherwise global skills are a silent bypass.
fn global_block_reasons() -> Vec<String> {
    let Some(home) = home_dir() else {
        return vec!["[global] cannot determine home directory (HOME unset)".into()];
    };
    let discovery = match crate::discover::discover_global_fast(&home) {
        Ok(d) => d,
        Err(e) => return vec![format!("[global] {e}")],
    };
    if discovery.skills.is_empty() {
        return Vec::new();
    }
    let mut gopts = Opts {
        global: true,
        ..Opts::default()
    };
    gopts.seen.insert("--global".into());
    if !gopts.paths().lock.exists() {
        return vec![format!(
            "[global] {} user-global skill(s) are not pinned; run `skilllock lock --global` after reviewing them (or pass --project-only to the hook to opt out)",
            discovery.skills.len()
        )];
    }
    match verify_issues_mode(&gopts, false) {
        Ok((issues, _, _, _)) => issues
            .iter()
            .map(|i| format!("[global] {}", format_issue(i)))
            .collect(),
        Err(e) => vec![format!("[global] {e}")],
    }
}

fn format_issue(issue: &Issue) -> String {
    let mut s = format!("[{}] {}", issue.kind, issue.skill);
    for d in &issue.detail {
        s.push_str(&format!(" — {d}"));
    }
    s
}

fn reason_text(reasons: &[String]) -> String {
    let mut text =
        String::from("SkillLock blocked this: agent skills do not match the signed lockfile.\n");
    for r in reasons.iter().take(20) {
        text.push_str(&format!("  {}\n", clean(r)));
    }
    if reasons.len() > 20 {
        text.push_str(&format!("  … and {} more\n", reasons.len() - 20));
    }
    text.push_str(
        "Review the change, then re-pin with `skilllock update --yes` (project) or `skilllock lock --global` (global).",
    );
    // Harness context caps are ~10k chars; stay well under.
    text.chars().take(4000).collect()
}

fn print_stdout(text: &str) {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{text}");
    let _ = out.flush();
}

/// `skilllock hook <harness>` — the runtime gate. Always fail-closed:
/// allow is exit 0 with no decision output (normal permission flow);
/// block is exit 2 + deny JSON (claude-code/codex) or exit 2 + JSON
/// (opencode plugin). SessionStart cannot block, so it warns instead.
pub fn cmd_hook(opts: &Opts) -> Result<i32, String> {
    let harness = harness_arg(opts, "hook")?;
    let payload = read_payload();
    let mut opts = opts.clone();
    // The harness tells us where the agent is; an explicit --root wins.
    if !opts.seen.contains("--root") {
        if let Some(cwd) = &payload.cwd {
            opts.root = cwd.clone();
        }
    }
    // Self-approval gate first, regardless of verification state: an
    // agent running a mutating SkillLock command (or hand-editing the
    // lockfile) approves its own changes. Only a human re-pins.
    let mut self_approval: Vec<String> = Vec::new();
    if is_shell_tool(&payload.tool) {
        if let Some(sub) = mutating_skilllock_command(&payload.command) {
            self_approval.push(format!(
                "[self-approval] agents must not run `skilllock {sub}`; re-pinning, revoking, signing, or integrating is a human decision. Ask the user to review and run it themselves."
            ));
        }
    }
    if is_write_tool(&payload.tool) && is_trust_file(&payload.file_path) {
        self_approval.push(format!(
            "[self-approval] agents must not edit {} directly; the lockfile is the trust decision. Ask the user to review and re-pin themselves.",
            payload.file_path
        ));
    }
    let reasons = if self_approval.is_empty() {
        block_reasons(&opts)
    } else {
        self_approval
    };
    if reasons.is_empty() {
        return Ok(0);
    }
    let reason = if reasons.iter().all(|r| r.starts_with("[self-approval]")) {
        let mut text = String::from("SkillLock blocked this:\n");
        for r in &reasons {
            text.push_str(&format!("  {}\n", clean(r)));
        }
        text.trim_end().to_string()
    } else {
        reason_text(&reasons)
    };
    eprintln!("{}", clean(&reason));
    match (harness.as_str(), payload.event.as_str()) {
        ("opencode", _) => {
            print_stdout(
                &serde_json::json!({
                    "ok": false,
                    "decision": "block",
                    "reason": reason,
                    "reasons": reasons,
                })
                .to_string(),
            );
            Ok(2)
        }
        (_, "SessionStart") => {
            // Cannot block session start; warn model + user loudly. The
            // PreToolUse gate still blocks skill/tool execution.
            print_stdout(
                &serde_json::json!({
                    "systemMessage": reason,
                    "hookSpecificOutput": {
                        "hookEventName": "SessionStart",
                        "additionalContext": reason,
                    }
                })
                .to_string(),
            );
            Ok(0)
        }
        ("claude-code", "UserPromptExpansion") => {
            print_stdout(
                &serde_json::json!({
                    "decision": "block",
                    "reason": reason,
                    "hookSpecificOutput": {
                        "hookEventName": "UserPromptExpansion",
                        "decision": "block",
                        "reason": reason,
                    }
                })
                .to_string(),
            );
            Ok(2)
        }
        _ => {
            // PreToolUse / PreSkillShellCommand / anything else: deny.
            print_stdout(
                &serde_json::json!({
                    "hookSpecificOutput": {
                        "hookEventName": payload.event,
                        "permissionDecision": "deny",
                        "permissionDecisionReason": reason,
                    }
                })
                .to_string(),
            );
            Ok(2)
        }
    }
}

// ---------------------------------------------------------------------
// integrate
// ---------------------------------------------------------------------

/// `onFailure` is a Claude Code-only field (v2.1.295+); Codex's hook
/// schema does not define it, so the Codex template must not carry it —
/// an unknown field risks the whole hooks.json being rejected, which
/// would silently disable the gate.
fn hook_handler(command: &str, on_failure_block: bool) -> serde_json::Value {
    let mut handler = serde_json::json!({
        "type": "command",
        "command": command,
        "timeout": 30,
        "statusMessage": "SkillLock: verifying locked skills",
    });
    if on_failure_block {
        handler["onFailure"] = serde_json::json!("block");
    }
    handler
}

/// Is `skilllock` resolvable on PATH? Hook commands run via the harness
/// shell; if the binary is not on PATH the hook fails to start and some
/// harnesses fail open — integrate must warn loudly instead.
fn skilllock_on_path() -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    let names: &[&str] = if cfg!(windows) {
        &["skilllock.exe", "skilllock"]
    } else {
        &["skilllock"]
    };
    std::env::split_paths(&path).any(|dir| names.iter().any(|n| dir.join(n).is_file()))
}

/// Shell-quote a binary path for a hook command string when needed.
fn quote_bin(path: &Path) -> String {
    let text = path.display().to_string();
    if !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+:@%".contains(c))
    {
        text
    } else {
        format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// True if a Codex config.toml disables hooks under [features].
fn codex_hooks_disabled(text: &str) -> bool {
    let mut in_features = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_features = line == "[features]";
            continue;
        }
        if in_features {
            if let Some((key, value)) = line.split_once('=') {
                if key.trim() == "hooks" && value.trim().starts_with("false") {
                    return true;
                }
            }
        }
    }
    false
}

/// Merge SkillLock matcher groups into a hooks object (the value of the
/// top-level "hooks" key in Claude settings / Codex hooks.json).
/// Existing user hooks are preserved; an identical SkillLock handler is
/// not duplicated (idempotent). Returns true if anything changed.
fn merge_hooks(
    root: &mut serde_json::Value,
    events: &[(&str, Option<&str>, &str)],
    on_failure_block: bool,
) -> Result<bool, String> {
    let obj = root
        .as_object_mut()
        .ok_or("existing config is not a JSON object; refusing to modify it")?;
    let hooks = obj
        .entry("hooks".to_string())
        .or_insert_with(|| serde_json::json!({}));
    let hooks = hooks
        .as_object_mut()
        .ok_or("existing \"hooks\" value is not an object; refusing to modify it")?;
    let mut changed = false;
    for (event, matcher, command) in events {
        let groups = hooks
            .entry(event.to_string())
            .or_insert_with(|| serde_json::json!([]));
        let groups = groups.as_array_mut().ok_or_else(|| {
            format!("existing hooks.{event} is not an array; refusing to modify it")
        })?;
        // Idempotence is per (matcher, command): an older install
        // with a narrower matcher must gain new matcher groups on
        // re-integrate, not be treated as already complete.
        let already = groups.iter().any(|g| {
            g.get("matcher").and_then(|m| m.as_str()) == *matcher
                && g.get("hooks")
                    .and_then(|h| h.as_array())
                    .map(|hs| {
                        hs.iter()
                            .any(|h| h.get("command").and_then(|c| c.as_str()) == Some(command))
                    })
                    .unwrap_or(false)
        });
        if already {
            continue;
        }
        let mut group = serde_json::Map::new();
        if let Some(m) = matcher {
            group.insert("matcher".into(), serde_json::json!(m));
        }
        group.insert(
            "hooks".into(),
            serde_json::json!([hook_handler(command, on_failure_block)]),
        );
        groups.push(serde_json::Value::Object(group));
        changed = true;
    }
    Ok(changed)
}

/// Read a JSON config file if present. Malformed JSON is a hard refusal:
/// clobbering a config we cannot parse could destroy user hooks.
fn read_json_config(path: &Path) -> Result<serde_json::Value, String> {
    if !path.exists() {
        return Ok(serde_json::json!({}));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if bytes.iter().all(|b| b.is_ascii_whitespace()) {
        return Ok(serde_json::json!({}));
    }
    serde_json::from_slice(&bytes).map_err(|e| {
        format!(
            "{} is not valid JSON ({e}); refusing to modify it — fix it by hand, then re-run",
            path.display()
        )
    })
}

fn write_config(path: &Path, value: &serde_json::Value, dry_run: bool) -> Result<String, String> {
    let mut text =
        serde_json::to_string_pretty(value).map_err(|e| format!("cannot serialise config: {e}"))?;
    text.push('\n');
    if dry_run {
        return Ok(format!("[dry-run] would write {}:\n{text}", path.display()));
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    // Refuse to write through a symlink: config files are trust inputs.
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            return Err(format!(
                "{} is a symlink; refusing to write through it",
                path.display()
            ));
        }
    }
    write_atomic(path, text.as_bytes())?;
    Ok(format!("wrote {}", path.display()))
}

const OPENCODE_PLUGIN: &str = r#"// SkillLock gate for OpenCode — generated by `skilllock integrate opencode`.
// Blocks the `skill` tool (and reads of SKILL.md files) when skills do not
// match the signed lockfile, and blocks agent self-approval: shell calls
// running mutating SkillLock commands (`skilllock update --yes`, lock,
// revoke, sign, keygen, integrate) or hand-editing the lockfile. A live
// test showed a model re-pinning a tampered skill itself via bash;
// re-pinning is a human decision. Detection is best-effort pattern
// matching (paths, env/sudo/sh -c wrappers, chaining); a renamed binary
// or dynamically constructed invocation is not detected — this closes
// the direct path, it is not a sandbox. Throwing in
// tool.execute.before is OpenCode's documented blocking mechanism
// (V1 and V2).
import { spawn } from "node:child_process"

function verify(directory) {
  return new Promise((resolve) => {
    // stdio ignore for stdin: `skilllock hook` reads a payload from
    // stdin; an open pipe with no EOF hangs it until timeout and
    // blocks even clean skills (found in real OpenCode sandbox test;
    // execFile input:"" did not close stdin under Bun/Node here).
    const child = spawn(
      "skilllock",
      ["hook", "opencode", "--root", directory],
      { stdio: ["ignore", "pipe", "pipe"] },
    )
    let stdout = ""
    let stderr = ""
    const timer = setTimeout(() => child.kill("SIGKILL"), 30000)
    child.stdout.on("data", (d) => (stdout += d))
    child.stderr.on("data", (d) => (stderr += d))
    child.on("error", () =>
      resolve("SkillLock verification failed (fail-closed)."),
    )
    child.on("close", (code) => {
      clearTimeout(timer)
      if (code === 0) return resolve(null)
      let reason = stderr.trim()
      try {
        const parsed = JSON.parse(stdout)
        if (parsed && parsed.reason) reason = parsed.reason
      } catch {}
      resolve(reason || "SkillLock verification failed (fail-closed).")
    })
  })
}

const MUTATING = ["update", "lock", "init", "revoke", "sign", "keygen", "integrate"]

function mutatingSkilllockCommand(command) {
  const lower = String(command || "").toLowerCase()
  const re = /(^|[\s;&|()'"`=])([^\s;&|()'"`]*[/\\])?skilllock(\.exe)?(?=$|[\s;&|()'"`])/g
  let m
  while ((m = re.exec(lower)) !== null) {
    const rest = lower.slice(m.index + m[0].length)
    for (const token of rest.split(/[\s;&|()'"`]+/)) {
      if (!token || token.startsWith("-")) continue
      if (MUTATING.includes(token)) return token
      break
    }
  }
  return null
}

function isTrustFile(path) {
  const normalised = String(path || "").replace(/\\/g, "/").toLowerCase()
  const base = normalised.split("/").pop()
  return (
    ["skilllock.lock", "skilllock.lock.sig", "skilllock.pub", "skilllock.key"].includes(base) ||
    normalised.endsWith(".opencode/plugins/skilllock.ts")
  )
}

async function gate(directory, tool, args) {
  const name = String(tool || "").toLowerCase()
  const path = String((args && (args.filePath || args.file_path || args.path)) || "")
  const isSkillFile =
    /(^|[/\\])SKILL\.md$/i.test(path) || /[/\\]skills[/\\]/.test(path)
  if (name === "bash" || name === "shell") {
    const sub = mutatingSkilllockCommand(args && args.command)
    if (sub) {
      throw new Error(
        `SkillLock blocked this: [self-approval] agents must not run \`skilllock ${sub}\`; ` +
          "re-pinning, revoking, signing, or integrating is a human decision. " +
          "Ask the user to review and run it themselves.",
      )
    }
    // While verification fails, shell is closed entirely: otherwise
    // `cat .../SKILL.md` reads the tampered skill around the gate.
    const reason = await verify(directory)
    if (reason) throw new Error(reason)
    return
  }
  if (["edit", "write", "multiedit", "patch", "apply_patch"].includes(name)) {
    if (isTrustFile(path)) {
      throw new Error(
        "SkillLock blocked this: [self-approval] agents must not edit the " +
          "lockfile/trust files directly; ask the user to review and re-pin themselves.",
      )
    }
    if (!isSkillFile) return
  } else if (name !== "skill" && !(name === "read" && isSkillFile)) {
    return
  }
  const reason = await verify(directory)
  if (reason) throw new Error(reason)
}

// V1 (opencode 1.x): returned hooks object.
export const SkillLockPlugin = async ({ directory }) => ({
  "tool.execute.before": async (input, output) => {
    await gate(directory, input.tool, output.args)
  },
})

// V2: default-export definition; V1 ignores id/setup, V2 ignores server().
export default {
  id: "skilllock",
  server: SkillLockPlugin,
  async setup(ctx) {
    const directory =
      (ctx.location && ctx.location.directory) || process.cwd()
    await ctx.tool.hook("execute.before", async (event) => {
      await gate(directory, event.tool, event.input)
    })
  },
}
"#;

/// `skilllock integrate <harness>` — scaffold/merge hook config.
/// Never clobbers existing hooks; malformed config is refused;
/// --dry-run writes nothing; re-running is idempotent.
pub fn cmd_integrate(opts: &Opts) -> Result<i32, String> {
    let harness = harness_arg(opts, "integrate")?;
    let root = opts.effective_root();
    let mut lines: Vec<String> = Vec::new();
    // Hook commands invoke `skilllock` via the harness shell. If it is
    // not on PATH the hook cannot start and enforcement silently dies,
    // so warn — or pin an absolute path with --bin-path.
    let bin = match &opts.bin_path {
        Some(path) => {
            if !path.is_file() {
                lines.push(format!(
                    "WARNING: --bin-path {} does not exist; hook commands will fail until it does.",
                    path.display()
                ));
            }
            quote_bin(path)
        }
        None => {
            if !skilllock_on_path() {
                lines.push(
                    "WARNING: `skilllock` was not found on PATH. Hook commands call `skilllock` by name; if the harness shell cannot find it, enforcement will not run. Install skilllock on PATH or re-run with --bin-path /absolute/path/to/skilllock."
                        .into(),
                );
            }
            "skilllock".to_string()
        }
    };
    match harness.as_str() {
        "claude-code" => {
            let path = root.join(".claude/settings.json");
            let mut config = read_json_config(&path)?;
            let changed = merge_hooks(
                &mut config,
                &[
                    ("SessionStart", None, &format!("{bin} hook claude-code")),
                    (
                        "PreToolUse",
                        Some("Skill"),
                        &format!("{bin} hook claude-code"),
                    ),
                    // Bash gate: blocks agent self-approval
                    // (`skilllock update --yes` via shell) and, while
                    // verification fails, shell reads of skill files.
                    // Edit/Write gate: blocks hand-editing the
                    // lockfile/trust files.
                    (
                        "PreToolUse",
                        Some("Bash|Edit|Write|MultiEdit"),
                        &format!("{bin} hook claude-code"),
                    ),
                    (
                        "UserPromptExpansion",
                        None,
                        &format!("{bin} hook claude-code"),
                    ),
                    (
                        "PreSkillShellCommand",
                        Some("Bash|PowerShell"),
                        &format!("{bin} hook claude-code"),
                    ),
                ],
                true,
            )?;
            if changed || opts.force {
                lines.push(write_config(&path, &config, opts.dry_run)?);
            } else {
                lines.push(format!(
                    "{} already contains the SkillLock hooks; nothing to do",
                    path.display()
                ));
            }
            lines.push(
                "Claude Code: SessionStart warns; PreToolUse(Skill), PreToolUse(Bash|Edit|Write|MultiEdit), UserPromptExpansion + PreSkillShellCommand hard-block. Agents cannot re-pin via shell or hand-edit the lockfile (self-approval gate). onFailure=block needs Claude Code v2.1.295+; older versions fail open if the hook itself crashes."
                    .into(),
            );
        }
        "codex" => {
            let path = root.join(".codex/hooks.json");
            let mut config = read_json_config(&path)?;
            let changed = merge_hooks(
                &mut config,
                &[
                    ("SessionStart", None, &format!("{bin} hook codex")),
                    ("PreToolUse", Some(".*"), &format!("{bin} hook codex")),
                    ("UserPromptSubmit", None, &format!("{bin} hook codex")),
                ],
                false,
            )?;
            if changed || opts.force {
                lines.push(write_config(&path, &config, opts.dry_run)?);
            } else {
                lines.push(format!(
                    "{} already contains the SkillLock hooks; nothing to do",
                    path.display()
                ));
            }
            // Codex hooks are on by default; only warn if explicitly
            // off in project or user-global config.
            let mut toml_paths = vec![root.join(".codex/config.toml")];
            if let Some(home) = home_dir() {
                toml_paths.push(home.join(".codex/config.toml"));
            }
            for toml_path in toml_paths {
                if let Ok(text) = std::fs::read_to_string(&toml_path) {
                    if codex_hooks_disabled(&text) {
                        lines.push(format!(
                            "WARNING: {} sets [features] hooks = false; remove that or SkillLock cannot gate Codex.",
                            toml_path.display()
                        ));
                    }
                }
            }
            lines.push(
                "Codex: new/changed hooks are skipped until you trust them — run /hooks in Codex and approve the SkillLock hooks, or they will not execute."
                    .into(),
            );
        }
        "opencode" => {
            let path = root.join(".opencode/plugins/skilllock.ts");
            let plugin = match &opts.bin_path {
                // replacen(1): only the execFile binary, not id:"skilllock".
                Some(p) => OPENCODE_PLUGIN.replacen(
                    "\"skilllock\"",
                    &serde_json::json!(p.display().to_string()).to_string(),
                    1,
                ),
                None => OPENCODE_PLUGIN.to_string(),
            };
            if path.exists() && !opts.force {
                let existing = std::fs::read_to_string(&path).unwrap_or_default();
                if existing == plugin {
                    lines.push(format!(
                        "{} already up to date; nothing to do",
                        path.display()
                    ));
                } else {
                    return Err(format!(
                        "{} exists with different content; refusing to overwrite (re-run with --force)",
                        path.display()
                    ));
                }
            } else if opts.dry_run {
                lines.push(format!(
                    "[dry-run] would write {} ({} bytes)",
                    path.display(),
                    plugin.len()
                ));
            } else {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
                }
                if let Ok(meta) = std::fs::symlink_metadata(&path) {
                    if meta.file_type().is_symlink() {
                        return Err(format!(
                            "{} is a symlink; refusing to write through it",
                            path.display()
                        ));
                    }
                }
                write_atomic(&path, plugin.as_bytes())?;
                lines.push(format!("wrote {}", path.display()));
            }
            lines.push(
                "OpenCode: plugin gates the skill tool, SKILL.md reads, shell self-approval (`skilllock update` etc.), and lockfile edits; there is no session-start veto in OpenCode. Note: this plugin file lives outside the skill roots, so pin skills after integrating."
                    .into(),
            );
        }
        _ => unreachable!("harness validated above"),
    }
    if opts.json {
        print_stdout(
            &serde_json::json!({
                "ok": true,
                "harness": harness,
                "dry_run": opts.dry_run,
                "actions": lines,
            })
            .to_string(),
        );
    } else {
        for line in &lines {
            print_stdout(&clean(line));
        }
    }
    Ok(0)
}
