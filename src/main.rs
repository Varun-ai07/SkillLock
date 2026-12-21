#![forbid(unsafe_code)]
use skilllock::commands::{self, Opts};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

const HELP: &str = "\
skilllock — a signed lockfile for AI agent skills

Pin the exact skills your agent loads, see what permissions they ask for,
block silent changes, and revoke a poisoned skill everywhere.

USAGE
  skilllock <command> [flags]

COMMANDS
  lock              Discover skills and write skilllock.lock (alias: init)
                    Preserves revocations; --force discards an unreadable
                    existing lockfile instead of refusing.
  verify            Fail if any locked skill changed, vanished, appeared,
                    or was revoked. Checks the signature when one exists.
  audit             Infer permissions per skill and grade risk with evidence
  list              List discovered skills with digest and risk
  update            Show the diff since lock; re-pin only with --yes
  revoke <skill>    Revoke a skill by name or digest; verify then fails
  keygen            Create an Ed25519 signing keypair (skilllock.key/.pub)
  sign              Sign skilllock.lock -> skilllock.lock.sig
  check-signature   Verify the lockfile signature
  doctor            Diagnose this project (skills, lockfile, signature)
  completions SHELL Print bash/zsh/fish shell completions
  hook HARNESS      Runtime gate for claude-code|codex|opencode hooks:
                    reads hook JSON on stdin, verifies, and BLOCKS
                    (exit 2 + deny JSON) on any mismatch. Fail-closed.
  integrate HARNESS Merge SkillLock hooks into claude-code
                    (.claude/settings.json), codex (.codex/hooks.json),
                    or opencode (.opencode/plugins/skilllock.ts).
                    Never clobbers existing hooks; --dry-run previews.

FLAGS
  --root DIR        Project root to scan (default: .)
                    Default lock/key/sig paths live in this root.
  --lock FILE       Lockfile path (default: <root>/skilllock.lock)
  --json            Machine-readable output (errors included)
  --yes             Accept the update diff and re-pin (update only)
  --reason TEXT     Reason recorded with a revocation (revoke only)
  --fail-on LEVEL   Audit exit threshold: low|medium|high|critical
                    (default: high; audit only)
  --key FILE        Signing key path (default: <root>/skilllock.key)
  --pub FILE        Public key path (default: <root>/skilllock.pub)
  --sig FILE        Signature path (default: <lockfile>.sig)
  --force           Discard unreadable lockfile (lock), overwrite an
                    existing signing keypair (keygen), or rewrite
                    integration config (integrate)
  --global          Operate on user-global skills (~/.claude/skills,
                    ~/.agents/skills, ~/.config/opencode/skills);
                    lockfile defaults to ~/.skilllock/skilllock.lock
  --dry-run         integrate: show changes, write nothing
  --project-only    hook: skip user-global skill verification
  --bin-path FILE   integrate: absolute skilllock path written into
                    hook commands (default: skilllock, via PATH)
  -h, --help        This help
  -V, --version     Version

  Flags accept --flag value and --flag=value. Use -- before a skill name
  that starts with a dash.

SKILL ROOTS SCANNED
  .opencode/skills/  .claude/skills/  .agents/skills/
  Without --root, the nearest skilllock.lock is found walking upward
  (subdirectory launches still verify the project). --global scans
  ~/.claude/skills, ~/.agents/skills, ~/.config/opencode/skills.
  (each immediate subfolder containing SKILL.md is one skill;
   symlinked skills/roots and special files are refused, .git is ignored)

EXIT CODES
  0 ok · 1 verification/audit failure · 2 usage or IO error
  hook: 0 allow · 2 block (harness deny protocol; never fail-open)
";

fn parse(args: &[String]) -> Result<(String, Opts), String> {
    let mut opts = Opts::default();
    let mut command: Option<String> = None;
    let mut positional_only = false;
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut help = false;
    let mut version = false;
    let mut i = 0;
    while i < args.len() {
        let raw = &args[i];
        if positional_only {
            push_positional(&mut command, &mut opts, raw);
            i += 1;
            continue;
        }
        let (arg, inline_value) = match raw.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => (flag, Some(value.to_string())),
            _ => (raw.as_str(), None),
        };
        let mut take_value = |name: &str, i: &mut usize| -> Result<String, String> {
            if !seen.insert(name.to_string()) {
                return Err(format!("flag {name} given more than once"));
            }
            if let Some(v) = &inline_value {
                return Ok(v.clone());
            }
            *i += 1;
            let v = args
                .get(*i)
                .cloned()
                .ok_or_else(|| format!("flag {name} needs a value"))?;
            if v.starts_with("--") && v.len() > 2 {
                return Err(format!(
                    "flag {name} needs a value (got {v:?}; use {name}=VALUE if the value really starts with --)"
                ));
            }
            Ok(v)
        };
        macro_rules! bool_flag {
            ($name:expr, $slot:expr) => {{
                if inline_value.is_some() {
                    return Err(format!("flag {} does not take a value", $name));
                }
                if !seen.insert($name.to_string()) {
                    return Err(format!("flag {} given more than once", $name));
                }
                $slot = true;
            }};
        }
        match arg {
            "--" => positional_only = true,
            "--json" => bool_flag!("--json", opts.json),
            "--yes" => bool_flag!("--yes", opts.yes),
            "--force" => bool_flag!("--force", opts.force),
            "--root" => opts.root = PathBuf::from(take_value("--root", &mut i)?),
            "--lock" => opts.lock = Some(PathBuf::from(take_value("--lock", &mut i)?)),
            "--reason" => opts.reason = Some(take_value("--reason", &mut i)?),
            "--key" => opts.key = Some(PathBuf::from(take_value("--key", &mut i)?)),
            "--pub" => opts.pubkey = Some(PathBuf::from(take_value("--pub", &mut i)?)),
            "--sig" => opts.sig = Some(PathBuf::from(take_value("--sig", &mut i)?)),
            "--fail-on" => opts.fail_on = Some(take_value("--fail-on", &mut i)?),
            "--global" => bool_flag!("--global", opts.global),
            "--dry-run" => bool_flag!("--dry-run", opts.dry_run),
            "--project-only" => bool_flag!("--project-only", opts.project_only),
            "--bin-path" => opts.bin_path = Some(PathBuf::from(take_value("--bin-path", &mut i)?)),
            "-h" | "--help" => {
                if inline_value.is_some() {
                    return Err("flag --help does not take a value".into());
                }
                help = true;
            }
            "-V" | "--version" => {
                if inline_value.is_some() {
                    return Err("flag --version does not take a value".into());
                }
                version = true;
            }
            other if other.starts_with('-') && other.len() > 1 => {
                return Err(format!("unknown flag {other}\n\n{HELP}"));
            }
            other => push_positional(&mut command, &mut opts, other),
        }
        i += 1;
    }
    if help || version {
        if command.is_some() || !opts.args.is_empty() {
            return Err("--help/--version cannot be combined with a command".into());
        }
        opts.seen = seen;
        let extra: Vec<&String> = opts
            .seen
            .iter()
            .filter(|f| !(version && f.as_str() == "--json"))
            .collect();
        if !extra.is_empty() {
            return Err(format!(
                "--help/--version cannot be combined with {}",
                extra
                    .iter()
                    .map(|f| f.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        return Ok(((if help { "help" } else { "version" }).into(), opts));
    }
    opts.seen = seen;
    command
        .map(|c| (c, opts))
        .ok_or_else(|| format!("no command given\n\n{HELP}"))
}

fn push_positional(command: &mut Option<String>, opts: &mut Opts, value: &str) {
    if command.is_none() {
        *command = Some(value.to_string());
    } else {
        opts.args.push(value.to_string());
    }
}

/// Reject flags/positionals a command does not accept, so a typo cannot be
/// silently ignored (`skilllock verify --yes` must not look like it pinned).
fn validate(command: &str, opts: &Opts) -> Result<(), String> {
    let want_args = if matches!(command, "revoke" | "completions" | "hook" | "integrate") {
        1
    } else {
        0
    };
    if opts.args.len() != want_args {
        return Err(format!(
            "command {command:?} takes {want_args} argument(s), got {}: {:?}",
            opts.args.len(),
            opts.args
        ));
    }
    // Every flag must belong to the command: a silently ignored flag
    // (`verify --yes`, `audit --lock x`) looks like it did something.
    let allowed: &[&str] = match command {
        "lock" | "init" => &["--root", "--lock", "--json", "--force", "--global"],
        "verify" => &["--root", "--lock", "--json", "--pub", "--sig", "--global"],
        "audit" => &["--root", "--json", "--fail-on", "--global"],
        "list" => &["--root", "--json", "--global"],
        "update" => &["--root", "--lock", "--json", "--yes", "--global"],
        "revoke" => &["--root", "--lock", "--json", "--reason", "--global"],
        "hook" => &[
            "--root",
            "--lock",
            "--json",
            "--pub",
            "--sig",
            "--fail-on",
            "--global",
            "--project-only",
        ],
        "integrate" => &["--root", "--json", "--dry-run", "--force", "--bin-path"],
        "keygen" => &["--root", "--json", "--key", "--pub", "--force"],
        "sign" => &["--root", "--lock", "--json", "--key", "--pub", "--sig"],
        "check-signature" => &["--root", "--lock", "--json", "--pub", "--sig"],
        "doctor" => &["--root", "--lock", "--json", "--key", "--pub", "--sig"],
        "completions" => &[],
        _ => &["--json"],
    };
    let allowed_set: BTreeSet<&str> = allowed.iter().copied().collect();
    for flag in &opts.seen {
        if !allowed_set.contains(flag.as_str()) {
            return Err(format!("flag {flag} is not valid for `{command}`"));
        }
    }
    Ok(())
}

fn print_out(text: &str) {
    let mut stdout = std::io::stdout().lock();
    match stdout.write_all(text.as_bytes()) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => std::process::exit(0),
        Err(_) => std::process::exit(2),
    }
}

fn report_error(message: &str, json: bool) -> i32 {
    if json {
        // Machine consumers get valid JSON on stdout even for errors;
        // the first line only, help text would break parsers.
        let first = message.lines().next().unwrap_or(message);
        print_out(&format!(
            "{}\n",
            serde_json::json!({"ok": false, "error": first})
        ));
    } else {
        eprintln!("error: {}", commands::clean(message));
    }
    2
}

fn run() -> i32 {
    // args_os, not args: std::env::args() panics on a non-UTF8 argument,
    // and hostile argv must be an error, never a crash.
    let raw_args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let json_requested = raw_args.iter().any(|a| a == "--json");
    let mut args: Vec<String> = Vec::with_capacity(raw_args.len());
    for a in raw_args {
        match a.into_string() {
            Ok(s) => args.push(s),
            Err(_) => {
                return report_error("arguments must be valid UTF-8", json_requested);
            }
        }
    }
    let (command, opts) = match parse(&args) {
        Ok(v) => v,
        Err(e) => return report_error(&e, json_requested),
    };
    let known = matches!(
        command.as_str(),
        "help"
            | "version"
            | "lock"
            | "init"
            | "verify"
            | "audit"
            | "list"
            | "update"
            | "revoke"
            | "keygen"
            | "sign"
            | "check-signature"
            | "doctor"
            | "completions"
            | "hook"
            | "integrate"
    );
    if !known {
        return report_error(
            &format!("unknown command {command:?}\n\n{HELP}"),
            json_requested,
        );
    }
    if let Err(e) = validate(&command, &opts) {
        return report_error(&e, opts.json);
    }
    let result = match command.as_str() {
        "help" => {
            print_out(HELP);
            Ok(0)
        }
        "version" => {
            if opts.json {
                print_out(&format!(
                    "{}\n",
                    serde_json::json!({"ok": true, "version": env!("CARGO_PKG_VERSION")})
                ));
            } else {
                print_out(&format!(
                    "skilllock {} ({}/{}, {})\n",
                    env!("CARGO_PKG_VERSION"),
                    std::env::consts::OS,
                    std::env::consts::ARCH,
                    if cfg!(debug_assertions) {
                        "debug"
                    } else {
                        "release"
                    }
                ));
            }
            Ok(0)
        }
        "lock" | "init" => commands::cmd_lock(&opts),
        "verify" => commands::cmd_verify(&opts),
        "audit" => commands::cmd_audit(&opts),
        "list" => commands::cmd_list(&opts),
        "update" => commands::cmd_update(&opts),
        "revoke" => commands::cmd_revoke(&opts),
        "keygen" => commands::cmd_keygen(&opts),
        "sign" => commands::cmd_sign(&opts),
        "check-signature" => commands::cmd_check_signature(&opts),
        "doctor" => commands::cmd_doctor(&opts),
        "completions" => commands::cmd_completions(&opts),
        "hook" => skilllock::hooks::cmd_hook(&opts),
        "integrate" => skilllock::hooks::cmd_integrate(&opts),
        _ => unreachable!("known commands checked above"),
    };
    match result {
        Ok(code) => code,
        Err(e) => report_error(&e, opts.json),
    }
}

fn main() -> ExitCode {
    ExitCode::from(u8::try_from(run()).unwrap_or(2))
}
