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
    let reasons = block_reasons(&opts);
    if reasons.is_empty() {
        return Ok(0);
    }
    let reason = reason_text(&reasons);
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

fn hook_handler(command: &str) -> serde_json::Value {
    serde_json::json!({
        "type": "command",
        "command": command,
        "timeout": 30,
        "onFailure": "block",
        "statusMessage": "SkillLock: verifying locked skills",
    })
}

/// Merge SkillLock matcher groups into a hooks object (the value of the
/// top-level "hooks" key in Claude settings / Codex hooks.json).
/// Existing user hooks are preserved; an identical SkillLock handler is
/// not duplicated (idempotent). Returns true if anything changed.
fn merge_hooks(
    root: &mut serde_json::Value,
    events: &[(&str, Option<&str>, &str)],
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
        let already = groups.iter().any(|g| {
            g.get("hooks")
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
        group.insert("hooks".into(), serde_json::json!([hook_handler(command)]));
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
// match the signed lockfile. Throwing in tool.execute.before is OpenCode's
// documented blocking mechanism (V1 and V2).
import { execFile } from "node:child_process"

function verify(directory) {
  return new Promise((resolve) => {
    execFile(
      "skilllock",
      ["hook", "opencode", "--root", directory],
      { timeout: 30000 },
      (error, stdout, stderr) => {
        if (!error) return resolve(null)
        let reason = (stderr || "").trim()
        try {
          const parsed = JSON.parse(stdout)
          if (parsed && parsed.reason) reason = parsed.reason
        } catch {}
        resolve(reason || "SkillLock verification failed (fail-closed).")
      },
    )
  })
}

async function gate(directory, tool, args) {
  const isSkill = tool === "skill"
  const path = String((args && (args.filePath || args.file_path || args.path)) || "")
  const isSkillFile = /(^|[/\\])SKILL\.md$/.test(path) || path.includes("/skills/")
  if (!isSkill && !isSkillFile) return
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
    match harness.as_str() {
        "claude-code" => {
            let path = root.join(".claude/settings.json");
            let mut config = read_json_config(&path)?;
            let changed = merge_hooks(
                &mut config,
                &[
                    ("SessionStart", None, "skilllock hook claude-code"),
                    ("PreToolUse", Some("Skill"), "skilllock hook claude-code"),
                    ("UserPromptExpansion", None, "skilllock hook claude-code"),
                    (
                        "PreSkillShellCommand",
                        Some("Bash|PowerShell"),
                        "skilllock hook claude-code",
                    ),
                ],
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
                "Claude Code: SessionStart warns, PreToolUse(Skill) + UserPromptExpansion + PreSkillShellCommand hard-block. onFailure=block needs Claude Code v2.1.295+; older versions fail open if the hook itself crashes."
                    .into(),
            );
        }
        "codex" => {
            let path = root.join(".codex/hooks.json");
            let mut config = read_json_config(&path)?;
            let changed = merge_hooks(
                &mut config,
                &[
                    ("SessionStart", None, "skilllock hook codex"),
                    ("PreToolUse", Some(".*"), "skilllock hook codex"),
                    ("UserPromptSubmit", None, "skilllock hook codex"),
                ],
            )?;
            if changed || opts.force {
                lines.push(write_config(&path, &config, opts.dry_run)?);
            } else {
                lines.push(format!(
                    "{} already contains the SkillLock hooks; nothing to do",
                    path.display()
                ));
            }
            // Codex hooks are on by default; only warn if explicitly off.
            let toml_path = root.join(".codex/config.toml");
            if let Ok(text) = std::fs::read_to_string(&toml_path) {
                if text.lines().any(|l| {
                    let l = l.trim();
                    l.starts_with("hooks") && l.contains("false")
                }) {
                    lines.push(format!(
                        "WARNING: {} appears to set hooks = false; remove that or SkillLock cannot gate Codex.",
                        toml_path.display()
                    ));
                }
            }
            lines.push(
                "Codex: new/changed hooks are skipped until you trust them — run /hooks in Codex and approve the SkillLock hooks, or they will not execute."
                    .into(),
            );
        }
        "opencode" => {
            let path = root.join(".opencode/plugins/skilllock.ts");
            if path.exists() && !opts.force {
                let existing = std::fs::read_to_string(&path).unwrap_or_default();
                if existing == OPENCODE_PLUGIN {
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
                    OPENCODE_PLUGIN.len()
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
                write_atomic(&path, OPENCODE_PLUGIN.as_bytes())?;
                lines.push(format!("wrote {}", path.display()));
            }
            lines.push(
                "OpenCode: plugin gates the skill tool + SKILL.md reads; there is no session-start veto in OpenCode. Note: this plugin file lives outside the skill roots, so pin skills after integrating."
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
