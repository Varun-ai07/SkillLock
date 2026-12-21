use crate::discover::{self, Discovery};
use crate::lockfile::{Lockfile, Revocation, SkillEntry};
use crate::permissions::risk_rank;
use crate::sign;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

/// Print a line to stdout. A closed pipe (`skilllock list | head`) is a
/// normal end of output, not a panic: exit quietly like other Unix tools.
macro_rules! say {
    ($($arg:tt)*) => {{
        let line = format!($($arg)*);
        let mut stdout = std::io::stdout().lock();
        match writeln!(stdout, "{line}") {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("error: cannot write to stdout: {e}");
                std::process::exit(2);
            }
        }
    }};
}

#[derive(Debug, Clone)]
pub struct Opts {
    pub root: PathBuf,
    pub lock: Option<PathBuf>,
    pub json: bool,
    pub yes: bool,
    pub force: bool,
    pub reason: Option<String>,
    pub key: Option<PathBuf>,
    pub pubkey: Option<PathBuf>,
    pub sig: Option<PathBuf>,
    pub fail_on: Option<String>,
    /// Pin/verify user-global skills (~/.claude/skills etc.) instead of
    /// project skills; lockfile defaults to ~/.skilllock/skilllock.lock.
    pub global: bool,
    /// integrate: print what would change, write nothing.
    pub dry_run: bool,
    /// hook: do not also verify user-global skills.
    pub project_only: bool,
    /// integrate: absolute skilllock binary path for hook commands.
    pub bin_path: Option<PathBuf>,
    pub args: Vec<String>,
    /// Flags explicitly present, for per-command validation.
    pub seen: BTreeSet<String>,
}

impl Default for Opts {
    fn default() -> Self {
        Opts {
            root: PathBuf::from("."),
            lock: None,
            json: false,
            yes: false,
            force: false,
            reason: None,
            key: None,
            pubkey: None,
            sig: None,
            fail_on: None,
            global: false,
            dry_run: false,
            project_only: false,
            bin_path: None,
            args: Vec::new(),
            seen: BTreeSet::new(),
        }
    }
}

/// Resolved file locations. Defaults live in the project root, so
/// `--root proj` reads/writes `proj/skilllock.lock` etc. regardless of the
/// caller's working directory. The signature default follows the lockfile.
pub struct Paths {
    pub lock: PathBuf,
    pub key: PathBuf,
    pub pubkey: PathBuf,
    pub sig: PathBuf,
}

/// User home directory (HOME, or USERPROFILE on Windows).
pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()))
        .map(PathBuf::from)
}

/// Walk upward from `start` looking for skilllock.lock, like git/cargo
/// finding their project root. Returns the directory containing it.
pub fn find_lock_root(start: &Path) -> Option<PathBuf> {
    let abs = abs_norm(start);
    let mut dir: &Path = &abs;
    loop {
        if dir.join("skilllock.lock").is_file() {
            return Some(dir.to_path_buf());
        }
        dir = dir.parent()?;
    }
}

impl Opts {
    /// The directory skills are discovered from. With --global it is the
    /// home directory. An explicit --root is honoured exactly. Otherwise
    /// walk upward from the root (default cwd) to the nearest
    /// skilllock.lock so launching an agent in a subfolder still finds
    /// the project lockfile; with no lockfile anywhere, the root itself.
    pub fn effective_root(&self) -> PathBuf {
        if self.global {
            if let Some(home) = home_dir() {
                return home;
            }
        }
        if self.seen.contains("--root") {
            return self.root.clone();
        }
        find_lock_root(&self.root).unwrap_or_else(|| self.root.clone())
    }

    pub fn discover(&self) -> Result<Discovery, String> {
        self.discover_mode(true)
    }

    pub fn discover_mode(&self, infer: bool) -> Result<Discovery, String> {
        if self.global {
            let home = home_dir().ok_or("cannot determine home directory (HOME unset)")?;
            if infer {
                discover::discover_global(&home)
            } else {
                discover::discover_global_fast(&home)
            }
        } else if infer {
            discover::discover(&self.effective_root())
        } else {
            discover::discover_fast(&self.effective_root())
        }
    }

    pub fn paths(&self) -> Paths {
        // Avoid "./skilllock.lock" noise when root is the current directory.
        let base = if self.global {
            // Global trust files live together, not loose in $HOME.
            home_dir()
                .map(|h| h.join(".skilllock"))
                .unwrap_or_else(|| PathBuf::from(".skilllock"))
        } else if self.seen.contains("--root") {
            if self.root == std::path::Path::new(".") {
                PathBuf::new()
            } else {
                self.root.clone()
            }
        } else {
            // Subdirectory invocation: defaults follow the lockfile found
            // walking upward, so verify/sign/revoke act on the project.
            match find_lock_root(&self.root) {
                Some(dir) => dir,
                None if self.root == std::path::Path::new(".") => PathBuf::new(),
                None => self.root.clone(),
            }
        };
        let lock = self
            .lock
            .clone()
            .unwrap_or_else(|| base.join("skilllock.lock"));
        let sig = self.sig.clone().unwrap_or_else(|| {
            let mut s = lock.clone().into_os_string();
            s.push(".sig");
            PathBuf::from(s)
        });
        Paths {
            lock,
            sig,
            key: self
                .key
                .clone()
                .unwrap_or_else(|| base.join("skilllock.key")),
            pubkey: self
                .pubkey
                .clone()
                .unwrap_or_else(|| base.join("skilllock.pub")),
        }
    }
}

/// Skill content is untrusted: never let it inject terminal escape
/// sequences or other control characters into human output.
pub fn clean(s: &str) -> String {
    s.chars()
        .map(|c| {
            // Control chars plus Unicode bidi/format controls (U+202A-202E,
            // U+2066-2069, zero-widths, BOM): all can spoof terminal output.
            let spoof = c.is_control()
                || matches!(c,
                    '\u{200b}'..='\u{200f}'
                    | '\u{202a}'..='\u{202e}'
                    | '\u{2060}'..='\u{2064}'
                    | '\u{2066}'..='\u{2069}'
                    | '\u{feff}');
            if spoof && c != '\t' {
                '\u{fffd}'
            } else {
                c
            }
        })
        .collect()
}

fn clean_path(p: &std::path::Path) -> String {
    clean(&p.display().to_string())
}

/// Lexically normalised absolute path (no filesystem access, so it works
/// for paths that do not exist yet). Used to detect path aliasing such as
/// `sign --sig skilllock.lock`, which would overwrite the lockfile.
fn abs_norm(path: &Path) -> PathBuf {
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    let mut out = PathBuf::new();
    for comp in joined.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    // Resolve symlinks in the longest existing ancestor so aliasing via
    // a symlinked parent (`linkdir/skilllock.lock`) is still detected.
    let mut existing = out.clone();
    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    while !existing.exists() {
        match existing.file_name() {
            Some(name) => {
                suffix.push(name.to_os_string());
                existing.pop();
            }
            None => break,
        }
    }
    if let Ok(canon) = std::fs::canonicalize(&existing) {
        let mut resolved = canon;
        for part in suffix.iter().rev() {
            resolved.push(part);
        }
        return resolved;
    }
    out
}

fn ensure_distinct(a: &Path, a_label: &str, b: &Path, b_label: &str) -> Result<(), String> {
    let (na, nb) = (abs_norm(a), abs_norm(b));
    // Case-insensitive filesystems (default macOS/Windows): SKILLLOCK.LOCK
    // and skilllock.lock are the same file.
    let same = na == nb
        || (cfg!(any(target_os = "macos", target_os = "windows"))
            && na.to_string_lossy().to_lowercase() == nb.to_string_lossy().to_lowercase());
    if same {
        return Err(format!(
            "{a_label} and {b_label} are the same file ({}); refusing to overwrite it",
            clean_path(a)
        ));
    }
    Ok(())
}

/// Trust files (lock/key/pub/sig) must not live inside a scanned skill:
/// writing them there changes the skill being pinned, so verify could
/// never pass and the pin would include its own lockfile.
fn ensure_outside_skills(opts: &Opts, path: &Path, label: &str) -> Result<(), String> {
    let target = abs_norm(path);
    let base = opts.effective_root();
    let roots: &[&str] = if opts.global {
        discover::GLOBAL_SKILL_ROOTS
    } else {
        discover::SKILL_ROOTS
    };
    for rel in roots {
        let root = abs_norm(&base.join(rel));
        if target.starts_with(&root) {
            return Err(format!(
                "{label} {} is inside the scanned skill root {}; put it in the project root instead",
                clean_path(path),
                clean_path(&base.join(rel))
            ));
        }
    }
    Ok(())
}

/// Char-safe prefix (byte slicing could panic on a crafted lockfile).
fn short(hash: &str) -> String {
    hash.chars().take(12).collect()
}

fn emit_warnings(discovery: &Discovery, json: bool) {
    if !json {
        for w in &discovery.warnings {
            eprintln!("warning: {}", clean(w));
        }
    }
}

fn print_skills(skills: &[SkillEntry]) {
    for s in skills {
        say!(
            "  {:<28} {:<8} {}  {} file(s)  {}",
            clean(&s.name),
            s.permissions.risk,
            short(&s.digest),
            s.files.len(),
            clean(&s.source)
        );
    }
}

fn stale_sig_note(paths: &Paths, json: bool) {
    if paths.sig.exists() && !json {
        say!(
            "Note: {} is now stale. Re-sign with `skilllock sign`.",
            clean_path(&paths.sig)
        );
    }
}

pub fn cmd_lock(opts: &Opts) -> Result<i32, String> {
    let paths = opts.paths();
    ensure_outside_skills(opts, &paths.lock, "lockfile")?;
    let discovery = opts.discover()?;
    emit_warnings(&discovery, opts.json);
    let skills = discovery.skills;
    if skills.is_empty() {
        return Err(format!(
            "no skills found under {} (looked in .opencode/skills, .claude/skills, .agents/skills)",
            clean_path(&opts.root)
        ));
    }
    // Preserve revocations from an existing lockfile. If it exists but
    // cannot be read, refuse: silently forgetting revocations is exactly
    // the failure this tool exists to prevent. --force discards explicitly.
    let mut revocations = Vec::new();
    if paths.lock.exists() {
        match Lockfile::read(&paths.lock) {
            Ok(old) => revocations = old.revocations,
            Err(e) if !opts.force => {
                return Err(format!(
                    "{e}\nRefusing to overwrite it and silently drop any revocations it records. Fix it, or re-run with --force to discard it."
                ));
            }
            Err(e) => {
                eprintln!(
                    "warning: discarding unreadable lockfile (--force): {}",
                    clean(&e)
                );
            }
        }
    }
    let lock = Lockfile::new(skills.clone(), revocations);
    let revoked_pinned: Vec<String> = skills
        .iter()
        .filter(|s| lock.is_revoked(s).is_some())
        .map(|s| s.name.clone())
        .collect();
    lock.write(&paths.lock)?;
    if !revoked_pinned.is_empty() && !opts.json {
        say!(
            "Warning: pinned skill(s) {} are REVOKED; `skilllock verify` will fail until they are removed.",
            clean(&revoked_pinned.join(", "))
        );
    }
    if opts.json {
        say!(
            "{}",
            serde_json::json!({
                "ok": true,
                "lockfile": paths.lock.display().to_string(),
                "skills": skills,
                "revocations": lock.revocations,
                "warnings": discovery.warnings,
                "revoked_pinned": revoked_pinned,
                "stale_signature": paths.sig.exists(),
            })
        );
    } else {
        say!(
            "Locked {} skill(s) -> {}",
            skills.len(),
            clean_path(&paths.lock)
        );
        print_skills(&skills);
        let worst = skills
            .iter()
            .map(|s| risk_rank(&s.permissions.risk))
            .max()
            .unwrap_or(0);
        if worst >= risk_rank("high") {
            say!("\nWarning: high/critical risk skills were pinned. Run `skilllock audit` for evidence before trusting them.");
        }
        stale_sig_note(&paths, false);
    }
    Ok(0)
}

pub struct Issue {
    pub skill: String,
    pub kind: String,
    pub detail: Vec<String>,
}

pub fn issue_json(issues: &[Issue]) -> serde_json::Value {
    serde_json::Value::Array(
        issues
            .iter()
            .map(|i| {
                serde_json::json!({
                    "skill": i.skill,
                    "kind": i.kind,
                    "detail": i.detail,
                })
            })
            .collect(),
    )
}

pub fn diff(lock: &Lockfile, current: &[SkillEntry]) -> Vec<Issue> {
    diff_mode(lock, current, true)
}

pub fn diff_mode(lock: &Lockfile, current: &[SkillEntry], compare_permissions: bool) -> Vec<Issue> {
    let mut issues = Vec::new();
    let current_by_source: BTreeMap<&str, &SkillEntry> =
        current.iter().map(|s| (s.source.as_str(), s)).collect();
    let locked_sources: BTreeSet<&str> = lock.skills.iter().map(|s| s.source.as_str()).collect();

    for locked in &lock.skills {
        match current_by_source.get(locked.source.as_str()) {
            None => issues.push(Issue {
                skill: locked.name.clone(),
                kind: "missing".into(),
                detail: vec![format!("{} was locked but is gone", locked.source)],
            }),
            Some(cur) => {
                if let Some(rev) = lock.is_revoked(cur) {
                    issues.push(Issue {
                        skill: cur.name.clone(),
                        kind: "revoked".into(),
                        detail: vec![format!(
                            "digest {} is revoked{}",
                            short(&cur.digest),
                            if rev.reason.is_empty() {
                                String::new()
                            } else {
                                format!(": {}", rev.reason)
                            }
                        )],
                    });
                }
                // Compare the pinned file list itself, not only the digest:
                // a digest-only comparison trusts the lockfile's own claim.
                let cur_files: BTreeMap<&str, (&str, u64, bool)> = cur
                    .files
                    .iter()
                    .map(|f| (f.path.as_str(), (f.sha256.as_str(), f.size, f.executable)))
                    .collect();
                let locked_paths: BTreeSet<&str> =
                    locked.files.iter().map(|f| f.path.as_str()).collect();
                let mut detail = Vec::new();
                for f in &locked.files {
                    match cur_files.get(f.path.as_str()) {
                        None => detail.push(format!("removed  {}", f.path)),
                        Some((h, size, exec))
                            if *h != f.sha256 || *size != f.size || *exec != f.executable =>
                        {
                            detail.push(format!("modified {}", f.path))
                        }
                        _ => {}
                    }
                }
                for f in &cur.files {
                    if !locked_paths.contains(f.path.as_str()) {
                        detail.push(format!("added    {}", f.path));
                    }
                }
                if cur.digest != locked.digest && detail.is_empty() {
                    detail.push("digest changed".to_string());
                }
                if !detail.is_empty() {
                    issues.push(Issue {
                        skill: locked.name.clone(),
                        kind: "changed".into(),
                        detail,
                    });
                } else if cur.name != locked.name
                    || cur.description != locked.description
                    || (compare_permissions && cur.permissions != locked.permissions)
                {
                    // Content identical but recorded metadata differs: the
                    // lockfile was edited (e.g. risk grade lowered).
                    issues.push(Issue {
                        skill: locked.name.clone(),
                        kind: "lockfile-mismatch".into(),
                        detail: vec![
                            "recorded name/description/permissions differ from the skill on disk; the lockfile may have been edited".into(),
                        ],
                    });
                }
            }
        }
    }
    for cur in current {
        if !locked_sources.contains(cur.source.as_str()) {
            if lock.is_revoked(cur).is_some() {
                issues.push(Issue {
                    skill: cur.name.clone(),
                    kind: "revoked".into(),
                    detail: vec![format!(
                        "{} is present, unlocked, and its digest is revoked",
                        cur.source
                    )],
                });
            }
            issues.push(Issue {
                skill: cur.name.clone(),
                kind: "unlocked".into(),
                detail: vec![format!("{} is present but not in the lockfile", cur.source)],
            });
        }
    }
    issues
}

pub fn print_issues(issues: &[Issue]) {
    for issue in issues {
        say!("  [{}] {}", issue.kind, clean(&issue.skill));
        for d in &issue.detail {
            say!("      {}", clean(d));
        }
    }
}

/// Core verification shared by `verify` and `hook`: signature
/// fail-closed checks plus lockfile diff. Returns issues (empty = pass)
/// and the discovered skills. Err = lockfile unreadable/corrupt or
/// discovery refused — callers in hook mode must treat Err as block.
/// (issues, discovered skills, warnings, locked skill count)
pub type VerifyOutcome = (Vec<Issue>, Vec<SkillEntry>, Vec<String>, usize);

pub fn verify_issues(opts: &Opts) -> Result<VerifyOutcome, String> {
    verify_issues_mode(opts, true)
}

/// `infer=false` is the hook fast path: hashes, revocations, signature
/// and metadata still verified; permission inference (the expensive
/// text scan) and manifest comparison skipped. Used only when no
/// --fail-on threshold needs risk grades.
pub fn verify_issues_mode(opts: &Opts, infer: bool) -> Result<VerifyOutcome, String> {
    let paths = opts.paths();
    let lock = Lockfile::read(&paths.lock)?;
    let mut issues = Vec::new();
    // Signature downgrade is fail-closed: a public key with no signature
    // means the .sig was deleted; refuse rather than verify unsigned.
    if paths.pubkey.exists() && !paths.sig.exists() {
        issues.push(Issue {
            skill: "(lockfile)".into(),
            kind: "signature".into(),
            detail: vec![format!(
                "{} exists but {} is missing — signature was removed; refusing unsigned verify",
                clean_path(&paths.pubkey),
                clean_path(&paths.sig)
            )],
        });
        return Ok((issues, Vec::new(), Vec::new(), lock.skills.len()));
    }
    if paths.sig.exists() {
        if !paths.pubkey.exists() {
            return Err(format!(
                "signature {} exists but public key {} is missing; refusing to verify unsigned trust",
                clean_path(&paths.sig),
                clean_path(&paths.pubkey)
            ));
        }
        if !sign::check_signature(&paths.pubkey, &paths.lock, &paths.sig)? {
            issues.push(Issue {
                skill: "(lockfile)".into(),
                kind: "signature".into(),
                detail: vec![
                    "lockfile signature does not verify — the lockfile itself was changed after signing"
                        .into(),
                ],
            });
            return Ok((issues, Vec::new(), Vec::new(), lock.skills.len()));
        }
    }
    let discovery = opts.discover_mode(infer)?;
    let issues = diff_mode(&lock, &discovery.skills, infer);
    Ok((
        issues,
        discovery.skills,
        discovery.warnings,
        lock.skills.len(),
    ))
}

pub fn cmd_verify(opts: &Opts) -> Result<i32, String> {
    let paths = opts.paths();
    let (issues, _skills, warnings, locked) = verify_issues(opts)?;
    if opts.json {
        say!(
            "{}",
            serde_json::json!({
                "ok": issues.is_empty(),
                "skills": locked,
                "issues": issue_json(&issues),
                "warnings": warnings,
            })
        );
    } else if issues.is_empty() {
        say!(
            "OK  {} skill(s) match {} — nothing changed silently.",
            locked,
            clean_path(&paths.lock)
        );
    } else {
        say!(
            "FAIL  {} issue(s) against {}:",
            issues.len(),
            clean_path(&paths.lock)
        );
        print_issues(&issues);
        say!(
            "\nIf this change is intended, review it, then run `skilllock update --yes` to re-pin."
        );
    }
    Ok(if issues.is_empty() { 0 } else { 1 })
}

pub fn cmd_audit(opts: &Opts) -> Result<i32, String> {
    let fail_on = opts.fail_on.as_deref().unwrap_or("high");
    if !matches!(fail_on, "low" | "medium" | "high" | "critical") {
        return Err(format!(
            "--fail-on must be low|medium|high|critical, got {fail_on:?}"
        ));
    }
    let discovery = opts.discover()?;
    emit_warnings(&discovery, opts.json);
    let skills = discovery.skills;
    if skills.is_empty() {
        return Err("no skills found to audit".into());
    }
    let threshold = risk_rank(fail_on);
    let worst = skills
        .iter()
        .map(|s| risk_rank(&s.permissions.risk))
        .max()
        .unwrap_or(0);
    let worst_name = ["low", "medium", "high", "critical"][worst as usize];
    if opts.json {
        say!(
            "{}",
            serde_json::json!({
                "ok": worst < threshold,
                "worst": worst_name,
                "fail_on": fail_on,
                "skills": skills,
                "warnings": discovery.warnings,
            })
        );
    } else {
        say!(
            "Audit of {} skill(s) — inferred permissions, evidence shown:",
            skills.len()
        );
        for s in &skills {
            say!(
                "\n  {}  [{}]  {}",
                clean(&s.name),
                s.permissions.risk,
                clean(&s.source)
            );
            if !s.description.is_empty() {
                say!("    {}", clean(&s.description));
            }
            for r in &s.permissions.reasons {
                say!("    ! {}", clean(r));
            }
            if !s.permissions.network.is_empty() {
                say!("    network: {}", clean(&s.permissions.network.join(", ")));
            }
            if !s.permissions.env.is_empty() {
                say!("    env: {}", clean(&s.permissions.env.join(", ")));
            }
            if !s.permissions.tools.is_empty() {
                say!("    tools: {}", clean(&s.permissions.tools.join(", ")));
            }
            for e in s.permissions.shell.iter().take(4) {
                say!("    shell: {}", clean(e));
            }
            for e in s.permissions.filesystem.iter().take(4) {
                say!("    filesystem: {}", clean(e));
            }
        }
        say!("\nInference is heuristic. A clean audit is evidence, not a guarantee.");
    }
    Ok(if worst >= threshold { 1 } else { 0 })
}

pub fn cmd_list(opts: &Opts) -> Result<i32, String> {
    let discovery = opts.discover()?;
    emit_warnings(&discovery, opts.json);
    if opts.json {
        say!(
            "{}",
            serde_json::json!({
                "ok": true,
                "skills": discovery.skills,
                "warnings": discovery.warnings,
            })
        );
    } else if discovery.skills.is_empty() {
        say!("No skills found under {}.", clean_path(&opts.root));
    } else {
        say!("{} skill(s):", discovery.skills.len());
        print_skills(&discovery.skills);
    }
    Ok(0)
}

pub fn cmd_update(opts: &Opts) -> Result<i32, String> {
    let paths = opts.paths();
    ensure_outside_skills(opts, &paths.lock, "lockfile")?;
    let lock = Lockfile::read(&paths.lock)?;
    let discovery = opts.discover()?;
    emit_warnings(&discovery, opts.json);
    let current = discovery.skills;
    let issues = diff(&lock, &current);
    if issues.is_empty() {
        if opts.json {
            say!(
                "{}",
                serde_json::json!({"ok": true, "updated": false, "issues": []})
            );
        } else {
            say!("Already up to date — no changes to pin.");
        }
        return Ok(0);
    }
    if issues.iter().any(|i| i.kind == "revoked") {
        // Re-pinning must never bless a revoked digest: remove the skill
        // first. (Revocations are retained either way, so verify would
        // keep failing; refusing here makes that explicit.)
        if opts.json {
            say!(
                "{}",
                serde_json::json!({"ok": false, "updated": false, "issues": issue_json(&issues)})
            );
        } else {
            say!("Changes since lock:");
            print_issues(&issues);
            say!("\nNot re-pinned: a revoked skill is present. Remove it, then run `skilllock update --yes`.");
        }
        return Ok(1);
    }
    if current.is_empty() {
        return Err(
            "no skills found; refusing to re-pin an empty lockfile (wrong --root?). Delete the lockfile manually if removing every skill is intended."
                .into(),
        );
    }
    if !opts.yes {
        if opts.json {
            say!(
                "{}",
                serde_json::json!({"ok": false, "updated": false, "issues": issue_json(&issues)})
            );
        } else {
            say!("Changes since lock:");
            print_issues(&issues);
            say!(
                "\nNot re-pinned. Review the diff, then run `skilllock update --yes` to accept it."
            );
        }
        return Ok(1);
    }
    let new_lock = Lockfile::new(current, lock.revocations.clone());
    new_lock.write(&paths.lock)?;
    if opts.json {
        say!(
            "{}",
            serde_json::json!({
                "ok": true,
                "updated": true,
                "skills": new_lock.skills.len(),
                "stale_signature": paths.sig.exists(),
                "issues": issue_json(&issues),
            })
        );
    } else {
        say!("Changes since lock:");
        print_issues(&issues);
        say!(
            "\nRe-pinned {} skill(s) -> {}",
            new_lock.skills.len(),
            clean_path(&paths.lock)
        );
        stale_sig_note(&paths, false);
    }
    Ok(0)
}

pub fn cmd_revoke(opts: &Opts) -> Result<i32, String> {
    let paths = opts.paths();
    ensure_outside_skills(opts, &paths.lock, "lockfile")?;
    let target = opts
        .args
        .first()
        .ok_or("usage: skilllock revoke <skill-name|digest> [--reason TEXT]")?;
    let mut lock = Lockfile::read(&paths.lock)?;

    let by_name: Vec<&SkillEntry> = lock.skills.iter().filter(|s| &s.name == target).collect();
    let target_lower = target.to_lowercase();
    let by_digest: Vec<&SkillEntry> = lock
        .skills
        .iter()
        .filter(|s| {
            s.digest == target_lower
                || (target_lower.len() >= 12
                    && target_lower.chars().all(|c| c.is_ascii_hexdigit())
                    && s.digest.starts_with(&target_lower))
        })
        .collect();

    if by_name.len() == 1 && by_digest.len() == 1 && by_name[0].digest != by_digest[0].digest {
        return Err(format!(
            "{target:?} matches one skill by name and another by digest; revoke by full digest"
        ));
    }
    let (skill, digest) = if by_name.len() > 1 {
        let sources: Vec<&str> = by_name.iter().map(|s| s.source.as_str()).collect();
        return Err(format!(
            "skill name {:?} is ambiguous ({}); revoke by digest instead",
            target,
            sources.join(", ")
        ));
    } else if let Some(e) = by_name.first() {
        (e.name.clone(), e.digest.clone())
    } else if by_digest.len() > 1 {
        return Err(format!(
            "digest prefix {target:?} matches {} skills; use a longer prefix or the full digest",
            by_digest.len()
        ));
    } else if let Some(e) = by_digest.first() {
        (e.name.clone(), e.digest.clone())
    } else if crate::hash::is_sha256_hex(&target_lower) {
        // Pre-emptive revocation of a digest not currently locked.
        ("(unknown)".into(), target_lower.clone())
    } else if target_lower.chars().all(|c| c.is_ascii_hexdigit()) && !target_lower.is_empty() {
        return Err(format!(
            "{target:?} is not a locked skill and not a full 64-hex digest; partial digests cannot be revoked"
        ));
    } else {
        return Err(format!(
            "no locked skill named or matching digest {:?}; run `skilllock list`",
            target
        ));
    };

    if lock.revocations.iter().any(|r| r.digest == digest) {
        if opts.json {
            say!(
                "{}",
                serde_json::json!({"ok": true, "skill": skill, "digest": digest, "already_revoked": true})
            );
        } else {
            say!("{} ({}) is already revoked.", clean(&skill), short(&digest));
        }
        return Ok(0);
    }
    lock.revocations.push(Revocation {
        skill: skill.clone(),
        digest: digest.clone(),
        reason: opts.reason.clone().unwrap_or_default(),
        revoked_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    });
    lock.write(&paths.lock)?;
    if opts.json {
        say!(
            "{}",
            serde_json::json!({"ok": true, "skill": skill, "digest": digest, "already_revoked": false, "stale_signature": paths.sig.exists()})
        );
    } else {
        say!(
            "Revoked {} ({}). `skilllock verify` will now fail wherever this digest is present.",
            clean(&skill),
            short(&digest)
        );
        stale_sig_note(&paths, false);
    }
    Ok(0)
}

pub fn cmd_keygen(opts: &Opts) -> Result<i32, String> {
    let paths = opts.paths();
    ensure_distinct(&paths.key, "signing key", &paths.pubkey, "public key")?;
    ensure_outside_skills(opts, &paths.key, "signing key")?;
    ensure_outside_skills(opts, &paths.pubkey, "public key")?;
    let pub_hex = sign::keygen(&paths.key, &paths.pubkey, opts.force)?;
    if opts.json {
        say!(
            "{}",
            serde_json::json!({
                "ok": true,
                "key": paths.key.display().to_string(),
                "pub": paths.pubkey.display().to_string(),
                "public_key": pub_hex,
            })
        );
    } else {
        say!(
            "Signing key -> {} (0600 on Unix, keep secret, never commit)",
            clean_path(&paths.key)
        );
        say!(
            "Public key  -> {}  {}",
            clean_path(&paths.pubkey),
            short(&pub_hex)
        );
    }
    Ok(0)
}

pub fn cmd_sign(opts: &Opts) -> Result<i32, String> {
    let paths = opts.paths();
    ensure_distinct(&paths.sig, "signature", &paths.lock, "lockfile")?;
    ensure_distinct(&paths.sig, "signature", &paths.key, "signing key")?;
    ensure_distinct(&paths.lock, "lockfile", &paths.key, "signing key")?;
    ensure_outside_skills(opts, &paths.sig, "signature")?;
    // Never sign garbage: read the lockfile once, validate those exact
    // bytes, and sign the same bytes (no re-read race).
    let lock_bytes = std::fs::read(&paths.lock)
        .map_err(|e| format!("cannot read lockfile {}: {e}", clean_path(&paths.lock)))?;
    Lockfile::from_bytes(&lock_bytes, &paths.lock.display().to_string())?;
    if paths.pubkey.exists() {
        let expected = sign::public_hex_for_key(&paths.key)?;
        let recorded = std::fs::read_to_string(&paths.pubkey)
            .map_err(|e| format!("cannot read public key {}: {e}", clean_path(&paths.pubkey)))?;
        if recorded.trim().to_lowercase() != expected {
            return Err(format!(
                "public key {} does not match signing key {}; refusing to sign (verify would fail)",
                clean_path(&paths.pubkey),
                clean_path(&paths.key)
            ));
        }
    }
    let warnings = sign::sign_bytes(&paths.key, &lock_bytes, &paths.sig)?;
    if opts.json {
        say!(
            "{}",
            serde_json::json!({
                "ok": true,
                "signed": paths.lock.display().to_string(),
                "signature": paths.sig.display().to_string(),
                "warnings": warnings,
            })
        );
    } else {
        for w in &warnings {
            eprintln!("warning: {}", clean(w));
        }
        say!(
            "Signed {} -> {}",
            clean_path(&paths.lock),
            clean_path(&paths.sig)
        );
    }
    Ok(0)
}

pub fn cmd_check_signature(opts: &Opts) -> Result<i32, String> {
    let paths = opts.paths();
    let ok = sign::check_signature(&paths.pubkey, &paths.lock, &paths.sig)?;
    if opts.json {
        say!("{}", serde_json::json!({"ok": ok}));
    } else if ok {
        say!(
            "OK  signature verifies against {}.",
            clean_path(&paths.pubkey)
        );
    } else {
        say!("FAIL  signature does not verify — lockfile changed after signing, or wrong key.");
    }
    Ok(if ok { 0 } else { 1 })
}

/// First-run diagnostics: what SkillLock sees in this project and what to
/// do next. Never modifies anything.
pub fn cmd_doctor(opts: &Opts) -> Result<i32, String> {
    let paths = opts.paths();
    let mut checks: Vec<(String, bool, String)> = Vec::new();
    let discovery = opts.discover();
    match &discovery {
        Ok(d) => checks.push((
            "skills discovered".into(),
            !d.skills.is_empty(),
            format!(
                "{} skill(s) under {}",
                d.skills.len(),
                clean_path(&opts.effective_root())
            ),
        )),
        Err(e) => checks.push(("skills discovered".into(), false, clean(e))),
    }
    let lock_ok = match Lockfile::read(&paths.lock) {
        Ok(lock) => {
            checks.push((
                "lockfile".into(),
                true,
                format!(
                    "{} pins {} skill(s), {} revocation(s)",
                    clean_path(&paths.lock),
                    lock.skills.len(),
                    lock.revocations.len()
                ),
            ));
            true
        }
        Err(e) => {
            checks.push(("lockfile".into(), false, clean(&e)));
            false
        }
    };
    if paths.sig.exists() {
        if paths.pubkey.exists() {
            match sign::check_signature(&paths.pubkey, &paths.lock, &paths.sig) {
                Ok(true) => checks.push(("signature".into(), true, "verifies".into())),
                Ok(false) => checks.push((
                    "signature".into(),
                    false,
                    "does NOT verify — lockfile changed after signing".into(),
                )),
                Err(e) => checks.push(("signature".into(), false, clean(&e))),
            }
        } else {
            checks.push((
                "signature".into(),
                false,
                format!(
                    "{} exists but {} is missing (fail-closed)",
                    clean_path(&paths.sig),
                    clean_path(&paths.pubkey)
                ),
            ));
        }
    } else {
        checks.push((
            "signature".into(),
            lock_ok,
            "none (optional; run `skilllock keygen && skilllock sign`)".into(),
        ));
    }
    #[cfg(unix)]
    if paths.key.exists() {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(&paths.key) {
            let mode = meta.permissions().mode() & 0o777;
            checks.push((
                "signing key permissions".into(),
                mode & 0o077 == 0,
                format!("{} mode {mode:o}", clean_path(&paths.key)),
            ));
        }
    }
    let all_ok = checks.iter().all(|(_, ok, _)| *ok);
    if opts.json {
        say!(
            "{}",
            serde_json::json!({
                "ok": all_ok,
                "version": env!("CARGO_PKG_VERSION"),
                "checks": checks.iter().map(|(name, ok, detail)| {
                    serde_json::json!({"check": name, "ok": ok, "detail": detail})
                }).collect::<Vec<_>>(),
            })
        );
    } else {
        say!("skilllock {} — doctor", env!("CARGO_PKG_VERSION"));
        for (name, ok, detail) in &checks {
            say!(
                "  [{}] {:<26} {}",
                if *ok { "ok" } else { "!!" },
                name,
                detail
            );
        }
        if all_ok {
            say!("\nHealthy. In CI run: skilllock verify && skilllock audit --fail-on critical");
        } else {
            say!("\nNext: skilllock audit (review), then skilllock lock (pin). See docs/FAQ.md.");
        }
    }
    Ok(if all_ok { 0 } else { 1 })
}

const COMMANDS: &[&str] = &[
    "lock",
    "init",
    "verify",
    "audit",
    "list",
    "update",
    "revoke",
    "keygen",
    "sign",
    "check-signature",
    "doctor",
    "completions",
    "hook",
    "integrate",
];
const FLAGS: &[&str] = &[
    "--root",
    "--lock",
    "--json",
    "--yes",
    "--reason",
    "--fail-on",
    "--key",
    "--pub",
    "--sig",
    "--force",
    "--global",
    "--dry-run",
    "--project-only",
    "--bin-path",
    "--help",
    "--version",
];

/// Print shell completions (bash, zsh, or fish) to stdout.
pub fn cmd_completions(opts: &Opts) -> Result<i32, String> {
    let shell = opts
        .args
        .first()
        .ok_or("usage: skilllock completions <bash|zsh|fish>")?;
    let cmds = COMMANDS.join(" ");
    let flags = FLAGS.join(" ");
    match shell.as_str() {
        "bash" => say!(
            "_skilllock() {{ local cur; cur=\"${{COMP_WORDS[COMP_CWORD]}}\"; \
             if [ \"$COMP_CWORD\" -eq 1 ]; then COMPREPLY=( $(compgen -W \"{cmds}\" -- \"$cur\") ); \
             else COMPREPLY=( $(compgen -W \"{flags}\" -- \"$cur\") ); fi; }}; \
             complete -F _skilllock skilllock"
        ),
        "zsh" => say!(
            "#compdef skilllock\n_skilllock() {{ _arguments '1:command:({cmds})' '*:flag:({flags})' }}\n_skilllock \"$@\""
        ),
        "fish" => {
            for c in COMMANDS {
                say!("complete -c skilllock -n '__fish_use_subcommand' -a {c}");
            }
            for f in FLAGS {
                say!("complete -c skilllock -l {}", f.trim_start_matches('-'));
            }
        }
        other => {
            return Err(format!(
                "unknown shell {other:?}; expected bash, zsh, or fish"
            ))
        }
    }
    Ok(0)
}
