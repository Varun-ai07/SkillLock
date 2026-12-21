use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

#[cfg(unix)]
fn libc_o_nofollow() -> i32 {
    // O_NOFOLLOW value differs by OS; avoid a libc dependency for one flag.
    #[cfg(target_os = "linux")]
    {
        0o400000
    }
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
    {
        0x0100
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

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    hex(&h.finalize())
}

/// Stream-hash a file in fixed chunks: a multi-GB file inside a skill must
/// not be loaded into memory. Also returns up to `text_cap` bytes captured
/// from the *same* read pass, so audited text is exactly hashed text (no
/// TOCTOU gap). Errors if the file changes while being read.
pub fn hash_file(path: &Path, text_cap: usize) -> std::io::Result<(String, u64, Vec<u8>)> {
    use std::io::Read;
    // O_NOFOLLOW: if the file was swapped for a symlink after discovery
    // checked it, refuse instead of hashing content outside the skill.
    let mut opts = fs::OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc_o_nofollow());
    }
    let mut file = opts.open(path)?;
    let before = file.metadata()?;
    let mut h = Sha256::new();
    let mut size: u64 = 0;
    let mut text = Vec::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        size += n as u64;
        if text.len() < text_cap {
            let take = (text_cap - text.len()).min(n);
            text.extend_from_slice(&buf[..take]);
        }
    }
    let after = file.metadata()?;
    if before.len() != after.len()
        || before.modified().ok() != after.modified().ok()
        || size != after.len()
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "file changed while it was being hashed; re-run",
        ));
    }
    Ok((hex(&h.finalize()), size, text))
}

/// Skill digest over sorted `path\0filehash\n` lines. Input must already be
/// sorted by path; callers guarantee this (discovery sorts).
pub fn skill_digest(files: &[(String, String)]) -> String {
    let mut h = Sha256::new();
    for (path, hash) in files {
        h.update(path.as_bytes());
        h.update([0u8]);
        h.update(hash.as_bytes());
        h.update(b"\n");
    }
    hex(&h.finalize())
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Byte-based hex decode; never panics on non-ASCII input (string slicing
/// could panic on a multibyte key file).
pub fn unhex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim().as_bytes();
    if s.len() % 2 != 0 {
        return None;
    }
    let val = |c: u8| -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        }
    };
    s.chunks_exact(2)
        .map(|pair| Some(val(pair[0])? << 4 | val(pair[1])?))
        .collect()
}

pub fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_sha256_vector() {
        // SHA-256("abc") — FIPS 180-4 example.
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn digest_changes_with_content_and_path() {
        let a = vec![("SKILL.md".into(), sha256_hex(b"one"))];
        let b = vec![("SKILL.md".into(), sha256_hex(b"two"))];
        let c = vec![("OTHER.md".into(), sha256_hex(b"one"))];
        assert_ne!(skill_digest(&a), skill_digest(&b));
        assert_ne!(skill_digest(&a), skill_digest(&c));
        assert_eq!(skill_digest(&a), skill_digest(&a.clone()));
    }

    #[test]
    fn hex_roundtrip() {
        assert_eq!(unhex("00ff10").unwrap(), vec![0, 255, 16]);
        assert!(unhex("zz").is_none());
        assert!(unhex("abc").is_none());
        assert!(unhex("éééé").is_none());
        assert_eq!(unhex("00FF").unwrap(), vec![0, 255]);
        // Every nibble combination: | vs ^ mutants must die here.
        for hi in 0..16u8 {
            for lo in 0..16u8 {
                let text = format!("{hi:x}{lo:x}");
                assert_eq!(unhex(&text).unwrap(), vec![(hi << 4) | lo], "{text}");
            }
        }
    }
}
