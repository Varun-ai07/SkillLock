use crate::discover::{GLOBAL_SKILL_ROOTS, SKILL_ROOTS};
use crate::hash;
use crate::permissions::Permissions;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Refuse absurd lockfiles instead of trying to parse them into memory.
const MAX_LOCKFILE_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FileEntry {
    pub path: String,
    pub sha256: String,
    pub size: u64,
    /// Unix executable bit is pinned too: chmod +x on a skill script is
    /// a change. Defaults false so pre-0.3 lockfiles still read.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub executable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SkillEntry {
    pub name: String,
    pub source: String,
    pub description: String,
    pub digest: String,
    pub files: Vec<FileEntry>,
    pub permissions: Permissions,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Revocation {
    pub skill: String,
    pub digest: String,
    pub reason: String,
    pub revoked_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Lockfile {
    pub version: u32,
    /// Legacy field from 0.1.0. Accepted on read, never written: a volatile
    /// timestamp made lockfile bytes differ between identical runs.
    #[serde(default, skip_serializing)]
    pub generated_at: u64,
    pub skills: Vec<SkillEntry>,
    #[serde(default)]
    pub revocations: Vec<Revocation>,
}

/// Write bytes atomically: temp file in the same directory, fsync, rename.
/// A crash mid-write can never leave a truncated lockfile behind.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    write_atomic_mode(path, bytes, None)
}

/// Atomic write with optional Unix mode for the temp file (0600 for keys,
/// so the private key never exists with looser permissions, even briefly).
/// The temp name carries OS randomness and is created with O_EXCL
/// (`create_new`): a pre-planted symlink at a predictable temp path
/// (`.skilllock.lock.tmp-<pid>`) must never redirect the write.
pub fn write_atomic_mode(path: &Path, bytes: &[u8], mode: Option<u32>) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty());
    let dir: &Path = dir.unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "skilllock".into());
    let mut last_err: Option<std::io::Error> = None;
    for _ in 0..16 {
        let mut rand = [0u8; 8];
        getrandom::fill(&mut rand).map_err(|e| format!("cannot obtain OS randomness: {e}"))?;
        let tmp: PathBuf = dir.join(format!(".{name}.tmp-{}", hash::hex(&rand)));
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            if let Some(m) = mode {
                opts.mode(m);
            }
        }
        #[cfg(not(unix))]
        let _ = mode;
        let mut f = match opts.open(&tmp) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                last_err = Some(e);
                continue;
            }
            Err(e) => {
                return Err(format!("cannot write {}: {e}", path.display()));
            }
        };
        let write = (|| -> std::io::Result<()> {
            f.write_all(bytes)?;
            f.sync_all()?;
            drop(f);
            fs::rename(&tmp, path)?;
            #[cfg(unix)]
            {
                if let Ok(d) = fs::File::open(dir) {
                    let _ = d.sync_all();
                }
            }
            Ok(())
        })();
        if write.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        return write.map_err(|e| format!("cannot write {}: {e}", path.display()));
    }
    Err(format!(
        "cannot write {}: {}",
        path.display(),
        last_err.map(|e| e.to_string()).unwrap_or_default()
    ))
}

fn valid_rel_path(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && p.split('/').all(|c| {
            !c.is_empty()
                && c != "."
                && c != ".."
                && c != ".git"
                && crate::discover::safe_component(c)
        })
}

impl Lockfile {
    pub fn new(mut skills: Vec<SkillEntry>, mut revocations: Vec<Revocation>) -> Self {
        skills.sort_by(|a, b| a.source.cmp(&b.source));
        revocations.sort_by(|a, b| a.digest.cmp(&b.digest).then(a.skill.cmp(&b.skill)));
        Lockfile {
            version: 1,
            generated_at: 0,
            skills,
            revocations,
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self)
            .map(|s| s + "\n")
            .map_err(|e| e.to_string())
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        // Never write a lockfile our own reader would reject.
        self.validate()
            .map_err(|e| format!("refusing to write invalid lockfile: {e}"))?;
        write_atomic(path, self.to_json()?.as_bytes())
    }

    pub fn from_bytes(bytes: &[u8], label: &str) -> Result<Lockfile, String> {
        let text = String::from_utf8(bytes.to_vec())
            .map_err(|_| format!("lockfile {label} is not valid UTF-8 JSON"))?;
        let lock: Lockfile = serde_json::from_str(&text)
            .map_err(|e| format!("lockfile {label} is not valid SkillLock JSON: {e}"))?;
        lock.validate()
            .map_err(|e| format!("lockfile {label} is invalid: {e}"))?;
        Ok(lock)
    }

    pub fn read(path: &Path) -> Result<Lockfile, String> {
        // Stream with a hard cap: metadata-then-read would let a swapped
        // or growing file blow past the limit between check and read.
        use std::io::Read;
        // O_NONBLOCK + regular-file check: a FIFO at the lockfile path
        // must error, never hang the tool.
        let mut open_opts = fs::OpenOptions::new();
        open_opts.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            open_opts.custom_flags(o_nonblock()); // FIFO must error, never hang
        }
        let mut file = open_opts.open(path).map_err(|e| {
            format!(
                "cannot read lockfile {}: {e}. Run `skilllock lock` first.",
                path.display()
            )
        })?;
        if !file.metadata().map(|m| m.is_file()).unwrap_or(false) {
            return Err(format!(
                "lockfile {} is not a regular file; refusing to read it",
                path.display()
            ));
        }
        let mut bytes = Vec::new();
        std::io::Read::by_ref(&mut file)
            .take(MAX_LOCKFILE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("cannot read lockfile {}: {e}", path.display()))?;
        if bytes.len() as u64 > MAX_LOCKFILE_BYTES {
            return Err(format!(
                "lockfile {} exceeds {MAX_LOCKFILE_BYTES} bytes; refusing to parse it",
                path.display()
            ));
        }
        let text = String::from_utf8(bytes)
            .map_err(|_| format!("lockfile {} is not valid UTF-8 JSON", path.display()))?;
        let lock: Lockfile = serde_json::from_str(&text).map_err(|e| {
            format!(
                "lockfile {} is not valid SkillLock JSON: {e}",
                path.display()
            )
        })?;
        lock.validate()
            .map_err(|e| format!("lockfile {} is invalid: {e}", path.display()))?;
        Ok(lock)
    }

    /// Structural validation, fail closed. In particular each skill digest
    /// is recomputed from its file list: editing the digest alone (to bless
    /// changed content) is detected even without a signature.
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!(
                "unsupported version {} (this build reads version 1)",
                self.version
            ));
        }
        if self.skills.len() > 100_000 || self.revocations.len() > 100_000 {
            return Err("lockfile has an implausible number of entries".into());
        }
        let mut sources = BTreeSet::new();
        for skill in &self.skills {
            if skill.name.is_empty() || skill.name.chars().count() > 256 {
                return Err(format!("skill at {} has an invalid name", skill.source));
            }
            // Source must be exactly <known-root>/<one component>.
            let source_ok = SKILL_ROOTS
                .iter()
                .map(|r| r.to_string())
                .chain(GLOBAL_SKILL_ROOTS.iter().map(|r| format!("global/{r}")))
                .any(|root| {
                    skill
                        .source
                        .strip_prefix(&root)
                        .and_then(|rest| rest.strip_prefix('/'))
                        .map(|name| valid_rel_path(name) && !name.contains('/'))
                        .unwrap_or(false)
                });
            if !source_ok {
                return Err(format!(
                    "skill source {:?} is not a known skill location",
                    skill.source
                ));
            }
            // Identity is the directory name; a lockfile claiming a
            // different name for a source is edited or corrupt.
            if skill.source.rsplit('/').next() != Some(skill.name.as_str()) {
                return Err(format!(
                    "skill name {:?} does not match its source {}",
                    skill.name, skill.source
                ));
            }
            if skill.description.chars().count() > 4096 {
                return Err(format!(
                    "skill {} description is implausibly long",
                    skill.name
                ));
            }
            let perm = &skill.permissions;
            for list in [
                &perm.reasons,
                &perm.shell,
                &perm.network,
                &perm.filesystem,
                &perm.env,
                &perm.tools,
            ] {
                if list.len() > 4096 || list.iter().any(|x| x.chars().count() > 4096) {
                    return Err(format!(
                        "skill {} permission manifest is implausibly large",
                        skill.name
                    ));
                }
            }
            if skill.files.len() > 10_000 {
                return Err(format!("skill {} pins too many files", skill.name));
            }
            if !sources.insert(skill.source.clone()) {
                return Err(format!("duplicate skill source {}", skill.source));
            }
            if !hash::is_sha256_hex(&skill.digest) {
                return Err(format!("skill {} has a malformed digest", skill.name));
            }
            if skill.files.is_empty() || !skill.files.iter().any(|f| f.path == "SKILL.md") {
                return Err(format!("skill {} does not pin a SKILL.md", skill.name));
            }
            let mut paths = BTreeSet::new();
            let mut digest_input: Vec<(String, String)> = Vec::new();
            for f in &skill.files {
                if !valid_rel_path(&f.path) {
                    return Err(format!(
                        "skill {} pins an unsafe path {:?}",
                        skill.name, f.path
                    ));
                }
                if !paths.insert(f.path.to_lowercase()) {
                    return Err(format!(
                        "skill {} pins duplicate/case-colliding path {}",
                        skill.name, f.path
                    ));
                }
                if !hash::is_sha256_hex(&f.sha256) {
                    return Err(format!(
                        "skill {} file {} has a malformed hash",
                        skill.name, f.path
                    ));
                }
                digest_input.push((f.path.clone(), f.sha256.clone()));
            }
            digest_input.sort();
            if hash::skill_digest(&digest_input) != skill.digest {
                return Err(format!(
                    "skill {} digest does not match its pinned file list (lockfile was edited?)",
                    skill.name
                ));
            }
            if !matches!(
                skill.permissions.risk.as_str(),
                "low" | "medium" | "high" | "critical"
            ) {
                return Err(format!(
                    "skill {} has unknown risk grade {:?}",
                    skill.name, skill.permissions.risk
                ));
            }
        }
        let mut revoked = BTreeSet::new();
        for r in &self.revocations {
            if !hash::is_sha256_hex(&r.digest) {
                return Err(format!("revocation for {} has a malformed digest", r.skill));
            }
            if r.skill.chars().count() > 256 || r.reason.chars().count() > 4096 {
                return Err("revocation entry is implausibly large".into());
            }
            if !revoked.insert(r.digest.clone()) {
                return Err(format!("duplicate revocation for digest {}", r.digest));
            }
        }
        Ok(())
    }

    pub fn is_revoked(&self, skill: &SkillEntry) -> Option<&Revocation> {
        self.revocations.iter().find(|r| r.digest == skill.digest)
    }
}

#[cfg(unix)]
fn o_nonblock() -> i32 {
    #[cfg(target_os = "linux")]
    {
        0o4000
    }
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
    {
        0x0004
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd"
    )))]
    {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_rel_path_rejects_hostile_paths() {
        for good in ["SKILL.md", "a/b/c.txt", "with space.md", ".hidden/file"] {
            assert!(valid_rel_path(good), "{good:?} should be valid");
        }
        for bad in [
            "",
            "/etc/passwd",
            "../escape",
            "a/../b",
            "a/./b",
            "a//b",
            "a\\b",
            ".git/config",
            "a/.git/config",
            "CON.md",
            "trailing.",
            "evil\nname.md",
            "a/",
        ] {
            assert!(!valid_rel_path(bad), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn validate_caps_are_enforced() {
        let skill = |desc_len: usize, files: usize| SkillEntry {
            name: "demo".into(),
            source: ".opencode/skills/demo".into(),
            description: "x".repeat(desc_len),
            digest: hash::skill_digest(&[("SKILL.md".into(), hash::sha256_hex(b"b"))]),
            files: (0..files)
                .map(|i| FileEntry {
                    path: if i == 0 {
                        "SKILL.md".into()
                    } else {
                        format!("f{i}.txt")
                    },
                    sha256: hash::sha256_hex(b"b"),
                    size: 1,
                    executable: false,
                })
                .collect(),
            permissions: crate::permissions::infer(&[]),
        };
        // Digest only matches the single-file case; cap checks run first
        // for the oversized variants, which is what we assert.
        assert!(Lockfile::new(vec![skill(4097, 1)], vec![])
            .validate()
            .is_err());
        assert!(Lockfile::new(vec![skill(1, 10_001)], vec![])
            .validate()
            .is_err());
        let mut big_perm = skill(1, 1);
        big_perm.permissions.reasons = vec!["x".repeat(4097)];
        assert!(Lockfile::new(vec![big_perm], vec![]).validate().is_err());
    }
}
