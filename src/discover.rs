use crate::frontmatter;
use crate::hash;
use crate::lockfile::{FileEntry, SkillEntry};
use crate::permissions;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const SKILL_ROOTS: &[&str] = &[".opencode/skills", ".claude/skills", ".agents/skills"];

/// User-global skill roots, relative to the home directory. Agents load
/// these in every project, so a project-only lockfile cannot see them;
/// `skilllock lock --global` pins them in ~/.skilllock/skilllock.lock
/// with sources prefixed `global/`.
pub const GLOBAL_SKILL_ROOTS: &[&str] = &[
    ".claude/skills",
    ".agents/skills",
    ".config/opencode/skills",
];

/// Bounds so a hostile or accidental skill tree cannot exhaust memory or
/// hang the tool. Hashing itself streams, so file *size* is unbounded.
const MAX_FILES_PER_SKILL: usize = 10_000;
const MAX_DEPTH: usize = 32;
const TEXT_CAP_PER_FILE: usize = 1_048_576;
const TEXT_CAP_TOTAL: usize = 8 * 1_048_576;

/// A path component that can be pinned unambiguously on every OS:
/// no control/format characters (digest ambiguity, terminal spoofing),
/// no backslash (Windows separator), no trailing dot/space and no
/// Windows reserved device names (unrepresentable on Windows).
pub fn safe_component(name: &str) -> bool {
    if name.is_empty() || name.ends_with('.') || name.ends_with(' ') {
        return false;
    }
    if name.chars().any(|c| {
        c.is_control()
            || matches!(c, '\\' | '<' | '>' | ':' | '"' | '|' | '?' | '*')
            || matches!(c,
                '\u{200b}'..='\u{200f}'
                | '\u{202a}'..='\u{202e}'
                | '\u{2066}'..='\u{2069}'
                | '\u{feff}')
    }) {
        return false;
    }
    let stem = name.split('.').next().unwrap_or(name).to_uppercase();
    !matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn rel_slash(base: &Path, path: &Path) -> Result<String, String> {
    let rel = path
        .strip_prefix(base)
        .map_err(|_| format!("{} is outside {}", path.display(), base.display()))?;
    // Non-UTF8 names would lossy-convert and could collide with another
    // file's pinned path; refuse them instead of guessing.
    let mut parts = Vec::new();
    for component in rel.components() {
        let s = component.as_os_str().to_str().ok_or_else(|| {
            format!(
                "{} has a non-UTF8 name; SkillLock cannot pin it safely",
                path.display()
            )
        })?;
        if !safe_component(s) {
            return Err(format!(
                "{} has a name SkillLock cannot pin safely across operating systems (control character, backslash, trailing dot/space, or reserved device name)",
                path.display()
            ));
        }
        parts.push(s.to_string());
    }
    Ok(parts.join("/"))
}

fn collect_files(
    dir: &Path,
    base: &Path,
    depth: usize,
    out: &mut Vec<PathBuf>,
) -> Result<(), String> {
    if depth > MAX_DEPTH {
        return Err(format!(
            "skill {} nests deeper than {MAX_DEPTH} levels; refusing to pin it",
            base.display()
        ));
    }
    let entries = fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    let mut paths = Vec::new();
    for entry in entries {
        // Propagate read errors: silently skipping an unreadable entry
        // would pin a skill while ignoring part of its content.
        let entry = entry.map_err(|e| format!("cannot read entry in {}: {e}", dir.display()))?;
        paths.push(entry.path());
    }
    paths.sort();
    for path in paths {
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("cannot stat {}: {e}", path.display()))?;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
        if name.as_deref() == Some(".git") {
            // VCS internals (dir, file, or link) churn and are never loaded.
            continue;
        }
        #[cfg(unix)]
        if meta.is_file() {
            use std::os::unix::fs::MetadataExt;
            if meta.nlink() > 1 {
                return Err(format!(
                    "skill {} contains a hardlinked file ({}); its content can change via the outside link",
                    base.display(),
                    path.display()
                ));
            }
        }
        if meta.file_type().is_symlink() {
            // Fail closed: symlinked content could point outside the skill
            // root and change without the skill folder changing.
            return Err(format!(
                "skill {} contains a symlink ({}); SkillLock refuses to pin symlinked content",
                base.display(),
                path.display()
            ));
        }
        if meta.is_dir() {
            collect_files(&path, base, depth + 1, out)?;
        } else if meta.is_file() {
            out.push(path);
            if out.len() > MAX_FILES_PER_SKILL {
                return Err(format!(
                    "skill {} contains more than {MAX_FILES_PER_SKILL} files; refusing to pin it",
                    base.display()
                ));
            }
        } else {
            // FIFOs, sockets, devices: unpinnable content. Refuse rather
            // than silently ignore (and never open them — a FIFO would hang).
            return Err(format!(
                "skill {} contains a special file ({}); SkillLock refuses to pin it",
                base.display(),
                path.display()
            ));
        }
    }
    Ok(())
}

fn load_skill(root: &Path, dir: &Path, infer: bool) -> Result<(SkillEntry, Vec<String>), String> {
    let mut files = Vec::new();
    collect_files(dir, dir, 0, &mut files)?;
    files.sort();

    let mut entries = Vec::new();
    let mut digest_input = Vec::new();
    let mut texts = Vec::new();
    let mut text_budget = TEXT_CAP_TOTAL;
    let mut scan_truncated = false;
    let mut seen_paths = BTreeSet::new();
    for file in &files {
        let rel = rel_slash(dir, file)?;
        if !seen_paths.insert(rel.to_lowercase()) {
            return Err(format!(
                "skill {} contains case-colliding paths ({}); they cannot be pinned unambiguously across filesystems",
                dir.display(),
                rel
            ));
        }
        let cap = TEXT_CAP_PER_FILE.min(text_budget);
        let (sha, size, bytes) = hash::hash_file(file, cap)
            .map_err(|e| format!("cannot hash {}: {e}", file.display()))?;
        if size > bytes.len() as u64 {
            scan_truncated = true;
        }
        text_budget = text_budget.saturating_sub(bytes.len());
        texts.push((rel.clone(), String::from_utf8_lossy(&bytes).into_owned()));
        digest_input.push((rel.clone(), sha.clone()));
        #[cfg(unix)]
        let executable = {
            use std::os::unix::fs::PermissionsExt;
            fs::metadata(file)
                .map(|m| m.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
        };
        #[cfg(not(unix))]
        let executable = false;
        entries.push(FileEntry {
            path: rel,
            sha256: sha,
            size,
            executable,
        });
    }
    // Digest input must be sorted by pinned path, not filesystem order.
    digest_input.sort();
    entries.sort_by(|a, b| a.path.cmp(&b.path));

    let skill_md = texts
        .iter()
        .find(|(p, _)| p == "SKILL.md")
        .map(|(_, t)| t.as_str())
        .unwrap_or("");
    let fm = frontmatter::parse(skill_md);
    // Identity is the directory name. A frontmatter `name:` that disagrees
    // cannot impersonate another skill in listings, lockfiles, or revoke.
    let dir_name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("skill directory {} has a non-UTF8 name", dir.display()))?
        .to_string();
    let source = rel_slash(root, dir)?;

    // Hash-only mode (hook gate): skip permission inference, the
    // expensive text scan. Content identity is still fully verified;
    // only the recorded-manifest comparison is skipped by the caller.
    let mut permissions = if infer {
        permissions::infer(&texts)
    } else {
        permissions::Permissions {
            risk: "low".into(),
            reasons: Vec::new(),
            shell: Vec::new(),
            network: Vec::new(),
            filesystem: Vec::new(),
            env: Vec::new(),
            tools: Vec::new(),
        }
    };
    if scan_truncated {
        permissions.reasons.push(
            "skill content exceeds the audit scan budget; permission inference is partial"
                .to_string(),
        );
        permissions.reasons.sort();
        // Partially unscanned content must not pass a high threshold:
        // a payload past the scan cap is exactly where it would hide.
        if matches!(permissions.risk.as_str(), "low" | "medium") {
            permissions.risk = "high".to_string();
        }
    }

    let mut warnings = Vec::new();
    for f in &entries {
        if f.path != "SKILL.md" && f.path.ends_with("/SKILL.md") {
            warnings.push(format!(
                "{} contains a nested skill ({}); it is pinned as part of {} but not loaded separately",
                dir.display(),
                f.path,
                dir_name
            ));
        }
    }
    Ok((
        SkillEntry {
            name: dir_name,
            source,
            description: fm.description.unwrap_or_default(),
            digest: hash::skill_digest(&digest_input),
            files: entries,
            permissions,
        },
        warnings,
    ))
}

pub struct Discovery {
    pub skills: Vec<SkillEntry>,
    /// Non-fatal observations (e.g. a folder in a skill root with no
    /// SKILL.md — often a typo the user should hear about).
    pub warnings: Vec<String>,
}

/// Discover every skill under the known skill roots of `root`, sorted by
/// source path for deterministic output.
pub fn discover(root: &Path) -> Result<Discovery, String> {
    discover_from(root, SKILL_ROOTS, "", true)
}

/// Hash-only discovery for the hook gate (no permission inference).
pub fn discover_fast(root: &Path) -> Result<Discovery, String> {
    discover_from(root, SKILL_ROOTS, "", false)
}

/// Discover user-global skills under `home`; sources are prefixed
/// `global/` so they can never collide with project sources.
pub fn discover_global(home: &Path) -> Result<Discovery, String> {
    discover_from(home, GLOBAL_SKILL_ROOTS, "global/", true)
}

pub fn discover_global_fast(home: &Path) -> Result<Discovery, String> {
    discover_from(home, GLOBAL_SKILL_ROOTS, "global/", false)
}

fn discover_from(
    root: &Path,
    roots: &[&str],
    source_prefix: &str,
    infer: bool,
) -> Result<Discovery, String> {
    let root_meta = fs::metadata(root)
        .map_err(|e| format!("project root {} cannot be read: {e}", root.display()))?;
    if !root_meta.is_dir() {
        return Err(format!(
            "project root {} is not a directory",
            root.display()
        ));
    }
    let mut skills = Vec::new();
    let mut warnings = Vec::new();
    for rel_root in roots {
        // Every intermediate component must be a real directory: a
        // symlinked `.opencode` would silently redirect the whole skill
        // root outside the project even though `skills/` itself is real.
        let mut prefix = root.to_path_buf();
        let mut redirected = false;
        for comp in rel_root.split('/') {
            prefix.push(comp);
            match fs::symlink_metadata(&prefix) {
                Ok(m) if m.file_type().is_symlink() => {
                    return Err(format!(
                        "skill root component {} is a symlink; SkillLock refuses to follow it outside the project",
                        prefix.display()
                    ));
                }
                Ok(_) => {}
                Err(_) => {
                    redirected = true; // absent; handled below
                    break;
                }
            }
        }
        let _ = redirected;
        let dir = root.join(rel_root);
        let meta = match fs::symlink_metadata(&dir) {
            Ok(m) => m,
            Err(_) => continue, // root simply absent
        };
        if meta.file_type().is_symlink() {
            return Err(format!(
                "skill root {} is a symlink; SkillLock refuses to follow it outside the project",
                dir.display()
            ));
        }
        if !meta.is_dir() {
            warnings.push(format!(
                "{} exists but is not a directory; skipped",
                dir.display()
            ));
            continue;
        }
        let entries =
            fs::read_dir(&dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
        let mut children = Vec::new();
        for entry in entries {
            let entry =
                entry.map_err(|e| format!("cannot read entry in {}: {e}", dir.display()))?;
            children.push(entry.path());
        }
        children.sort();
        for child in children {
            let meta = fs::symlink_metadata(&child)
                .map_err(|e| format!("cannot stat {}: {e}", child.display()))?;
            if meta.file_type().is_symlink() {
                return Err(format!(
                    "{} is a symlink; SkillLock refuses to pin symlinked skills",
                    child.display()
                ));
            }
            if meta.is_dir() {
                if child.join("SKILL.md").is_file() {
                    // SKILL.md itself being a symlink is caught in collect_files.
                    {
                        let (mut entry, mut w) = load_skill(root, &child, infer)?;
                        if !source_prefix.is_empty() {
                            entry.source = format!("{source_prefix}{}", entry.source);
                        }
                        skills.push(entry);
                        warnings.append(&mut w);
                    }
                } else {
                    warnings.push(format!(
                        "{} has no SKILL.md; not treated as a skill",
                        child.display()
                    ));
                }
            } else {
                warnings.push(format!(
                    "{} is a file in a skill root; skills are folders containing SKILL.md",
                    child.display()
                ));
            }
        }
    }
    skills.sort_by(|a, b| a.source.cmp(&b.source));
    Ok(Discovery { skills, warnings })
}
