use crate::hash::{hex, unhex};
use crate::lockfile::{write_atomic, write_atomic_mode};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use std::fs;
use std::path::Path;

/// Key/signature files are tiny; refuse anything larger instead of reading
/// an unbounded file into memory.
const MAX_KEY_FILE_BYTES: u64 = 64 * 1024;
const MAX_SIGNED_FILE_BYTES: u64 = 64 * 1024 * 1024;

fn os_random_32() -> Result<[u8; 32], String> {
    // getrandom wraps the OS CSPRNG on every platform (getrandom(2),
    // BCryptGenRandom, arc4random_buf) — no /dev/urandom assumption.
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).map_err(|e| format!("cannot obtain OS randomness: {e}"))?;
    Ok(seed)
}

pub fn keygen(key_path: &Path, pub_path: &Path, force: bool) -> Result<String, String> {
    // Never write key material through a symlink, even with --force:
    // a planted link would redirect the private key to an attacker's file.
    for path in [key_path, pub_path] {
        if let Ok(m) = fs::symlink_metadata(path) {
            if m.file_type().is_symlink() {
                return Err(format!(
                    "{} is a symlink; refusing to write key material through it",
                    path.display()
                ));
            }
        }
    }
    if !force {
        for path in [key_path, pub_path] {
            if path.exists() {
                return Err(format!(
                    "{} already exists; refusing to overwrite a signing keypair (use --force if you mean it)",
                    path.display()
                ));
            }
        }
    }
    let signing = SigningKey::from_bytes(&os_random_32()?);
    let pub_hex = hex(signing.verifying_key().as_bytes());
    let key_existed = key_path.exists();
    // Atomic + 0600 from creation: no window where the key exists
    // world-readable, no truncated key after a crash.
    write_atomic_mode(
        key_path,
        format!("{}\n", hex(&signing.to_bytes())).as_bytes(),
        Some(0o600),
    )?;
    if let Err(e) = write_atomic(pub_path, format!("{pub_hex}\n").as_bytes()) {
        if !key_existed {
            let _ = fs::remove_file(key_path);
        }
        return Err(e);
    }
    Ok(pub_hex)
}

/// Public key hex belonging to a signing key file (for mismatch checks).
pub fn public_hex_for_key(key_path: &Path) -> Result<String, String> {
    let seed = read_hex_key(key_path, "signing key")?;
    let seed: [u8; 32] = seed
        .try_into()
        .map_err(|_| format!("signing key {} must be 32 bytes of hex", key_path.display()))?;
    Ok(hex(SigningKey::from_bytes(&seed)
        .verifying_key()
        .as_bytes()))
}

fn read_capped(path: &Path, what: &str, cap: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut open_opts = fs::OpenOptions::new();
    open_opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        open_opts.custom_flags(o_nonblock()); // FIFO must error, never hang
    }
    let mut file = open_opts
        .open(path)
        .map_err(|e| format!("cannot read {what} {}: {e}", path.display()))?;
    if !file.metadata().map(|m| m.is_file()).unwrap_or(false) {
        return Err(format!("{what} {} is not a regular file", path.display()));
    }
    let mut bytes = Vec::new();
    std::io::Read::by_ref(&mut file)
        .take(cap + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("cannot read {what} {}: {e}", path.display()))?;
    if bytes.len() as u64 > cap {
        return Err(format!(
            "{what} {} exceeds {cap} bytes; refusing to read it",
            path.display()
        ));
    }
    Ok(bytes)
}

fn read_hex_key(path: &Path, what: &str) -> Result<Vec<u8>, String> {
    let bytes = read_capped(path, what, MAX_KEY_FILE_BYTES)?;
    let text = String::from_utf8(bytes)
        .map_err(|_| format!("{what} {} is not valid hex text", path.display()))?;
    unhex(text.trim()).ok_or_else(|| format!("{what} {} is not valid hex", path.display()))
}

/// Sign `file`; returns human warnings (e.g. loose key permissions).
pub fn sign_file(key_path: &Path, file: &Path, sig_path: &Path) -> Result<Vec<String>, String> {
    #[allow(unused_mut)] // mutated only in the Unix permission check below
    let mut warnings = Vec::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(key_path) {
            let mode = meta.permissions().mode();
            if mode & 0o077 != 0 {
                warnings.push(format!(
                    "signing key {} is readable by group/others (mode {:o}); chmod 600 it",
                    key_path.display(),
                    mode & 0o777
                ));
            }
        }
    }
    let seed = read_hex_key(key_path, "signing key")?;
    let seed: [u8; 32] = seed
        .try_into()
        .map_err(|_| format!("signing key {} must be 32 bytes of hex", key_path.display()))?;
    let signing = SigningKey::from_bytes(&seed);
    let bytes = read_capped(file, "file to sign", MAX_SIGNED_FILE_BYTES)?;
    let sig = signing.sign(&bytes);
    write_atomic(sig_path, format!("{}\n", hex(&sig.to_bytes())).as_bytes())?;
    Ok(warnings)
}

/// Sign exact bytes already validated by the caller (no re-read race).
pub fn sign_bytes(key_path: &Path, bytes: &[u8], sig_path: &Path) -> Result<Vec<String>, String> {
    #[allow(unused_mut)] // mutated only in the Unix permission check below
    let mut warnings = Vec::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(key_path) {
            let mode = meta.permissions().mode();
            if mode & 0o077 != 0 {
                warnings.push(format!(
                    "signing key {} is readable by group/others (mode {:o}); chmod 600 it",
                    key_path.display(),
                    mode & 0o777
                ));
            }
        }
    }
    let seed = read_hex_key(key_path, "signing key")?;
    let seed: [u8; 32] = seed
        .try_into()
        .map_err(|_| format!("signing key {} must be 32 bytes of hex", key_path.display()))?;
    let sig = SigningKey::from_bytes(&seed).sign(bytes);
    write_atomic(sig_path, format!("{}\n", hex(&sig.to_bytes())).as_bytes())?;
    Ok(warnings)
}

pub fn check_signature(pub_path: &Path, file: &Path, sig_path: &Path) -> Result<bool, String> {
    let pub_bytes = read_hex_key(pub_path, "public key")?;
    let pub_bytes: [u8; 32] = pub_bytes
        .try_into()
        .map_err(|_| format!("public key {} must be 32 bytes of hex", pub_path.display()))?;
    let verifying = VerifyingKey::from_bytes(&pub_bytes)
        .map_err(|e| format!("public key {} is invalid: {e}", pub_path.display()))?;
    let sig_bytes = read_hex_key(sig_path, "signature")?;
    let sig_bytes: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| format!("signature {} must be 64 bytes of hex", sig_path.display()))?;
    let bytes = read_capped(file, "signed file", MAX_SIGNED_FILE_BYTES)?;
    // verify_strict rejects malleable/small-order signature encodings.
    Ok(verifying
        .verify_strict(&bytes, &Signature::from_bytes(&sig_bytes))
        .is_ok())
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
