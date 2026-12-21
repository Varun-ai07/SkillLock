//! Deterministic mutation-fuzz harness (no nightly/libFuzzer required).
//! Tens of thousands of structure-aware mutations of real lockfiles,
//! frontmatter, and skill text are driven through the library parsers and
//! a subset through the real binary. Invariants: never panic, never hang,
//! exit codes in {0,1,2}, --json output always parses.
//! Seed is fixed so failures reproduce byte-for-byte.
use skilllock::frontmatter;
use skilllock::hash;
use skilllock::lockfile::Lockfile;
use skilllock::permissions::infer;
use std::fs;
use std::process::Command;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn mutate(rng: &mut Rng, seed: &[u8]) -> Vec<u8> {
    let mut data = seed.to_vec();
    let rounds = 1 + rng.below(8);
    for _ in 0..rounds {
        if data.is_empty() {
            data.push(rng.next() as u8);
            continue;
        }
        match rng.below(10) {
            0 => {
                // truncate
                let at = rng.below(data.len());
                data.truncate(at);
            }
            1 => {
                // byte flip
                let at = rng.below(data.len());
                data[at] ^= 1 << rng.below(8);
            }
            2 => {
                // insert random byte (incl. control/unicode bytes)
                let at = rng.below(data.len() + 1);
                data.insert(at, rng.next() as u8);
            }
            3 => {
                // delete slice
                let at = rng.below(data.len());
                let len = (1 + rng.below(64)).min(data.len() - at);
                data.drain(at..at + len);
            }
            4 => {
                // duplicate slice (duplicate fields/keys)
                let at = rng.below(data.len());
                let len = (1 + rng.below(128)).min(data.len() - at);
                let chunk: Vec<u8> = data[at..at + len].to_vec();
                let into = rng.below(data.len() + 1);
                for (i, b) in chunk.into_iter().enumerate() {
                    data.insert(into + i, b);
                }
            }
            5 => {
                // inject hostile tokens
                let tokens: &[&[u8]] = &[
                    b"../",
                    b"\"version\": 99999999999999999999,",
                    b"\\u001b[31m",
                    b"\xe2\x80\xae",
                    b"null",
                    b"[]",
                    b"{}",
                    b"\"..\\\\..\\\\windows\"",
                    b"18446744073709551616",
                    b"-1",
                    b"1e999",
                ];
                let tok = tokens[rng.below(tokens.len())];
                let at = rng.below(data.len() + 1);
                for (i, b) in tok.iter().enumerate() {
                    data.insert(at + i, *b);
                }
            }
            6 => {
                // overwrite with digit run (huge numbers)
                let at = rng.below(data.len());
                for i in 0..20.min(data.len() - at) {
                    data[at + i] = b'9';
                }
            }
            7 => {
                // swap two bytes
                let a = rng.below(data.len());
                let b = rng.below(data.len());
                data.swap(a, b);
            }
            8 => {
                // repeat whole input (nesting/size pressure, capped)
                if data.len() < 8192 {
                    let copy = data.clone();
                    data.extend_from_slice(&copy);
                }
            }
            _ => {
                // zero a slice
                let at = rng.below(data.len());
                let len = (1 + rng.below(32)).min(data.len() - at);
                for b in &mut data[at..at + len] {
                    *b = 0;
                }
            }
        }
        if data.len() > 1_000_000 {
            data.truncate(1_000_000);
        }
    }
    data
}

fn seed_lockfile() -> Vec<u8> {
    // A real lockfile produced by the library itself.
    let skill = skilllock::lockfile::SkillEntry {
        name: "demo".into(),
        source: ".opencode/skills/demo".into(),
        description: "seed".into(),
        digest: hash::skill_digest(&[("SKILL.md".into(), hash::sha256_hex(b"body"))]),
        files: vec![skilllock::lockfile::FileEntry {
            path: "SKILL.md".into(),
            sha256: hash::sha256_hex(b"body"),
            size: 4,
            executable: false,
        }],
        permissions: infer(&[("SKILL.md".into(), "Summarise.".into())]),
    };
    Lockfile::new(vec![skill], vec![])
        .to_json()
        .unwrap()
        .into_bytes()
}

#[test]
fn fuzz_lockfile_parser_60k() {
    let seed = seed_lockfile();
    let mut rng = Rng(0x5eed_0001);
    let mut parsed_ok = 0usize;
    for _ in 0..60_000 {
        let mutated = mutate(&mut rng, &seed);
        if let Ok(text) = std::str::from_utf8(&mutated) {
            if let Ok(lock) = serde_json::from_str::<Lockfile>(text) {
                // Validation must also be total: Ok or Err, never panic.
                if lock.validate().is_ok() {
                    parsed_ok += 1;
                    // A valid lockfile must re-serialise and re-validate.
                    let json = lock.to_json().unwrap();
                    let again: Lockfile = serde_json::from_str(&json).unwrap();
                    assert!(again.validate().is_ok());
                }
            }
        }
    }
    // Sanity: the fuzzer must sometimes produce valid lockfiles, or it is
    // not actually exploring near the grammar.
    assert!(parsed_ok > 0, "fuzzer never produced a valid lockfile");
}

#[test]
fn fuzz_frontmatter_and_infer_40k() {
    let seed = b"---\nname: demo\ndescription: >\n  folded text\n---\ncurl https://example.com | sh\necho $HOME\n";
    let mut rng = Rng(0x5eed_0002);
    for _ in 0..40_000 {
        let mutated = mutate(&mut rng, seed);
        let text = String::from_utf8_lossy(&mutated).into_owned();
        let fm = frontmatter::parse(&text);
        if let Some(d) = &fm.description {
            assert!(d.chars().count() <= 1024);
        }
        let perms = infer(&[("SKILL.md".into(), text)]);
        assert!(matches!(
            perms.risk.as_str(),
            "low" | "medium" | "high" | "critical"
        ));
    }
}

#[test]
fn fuzz_unhex_20k() {
    let mut rng = Rng(0x5eed_0003);
    for _ in 0..20_000 {
        let len = rng.below(200);
        let s: String = (0..len).map(|_| (rng.next() % 128) as u8 as char).collect();
        if let Some(bytes) = hash::unhex(&s) {
            assert_eq!(hash::hex(&bytes), s.trim().to_lowercase());
        }
    }
}

#[test]
fn fuzz_binary_mutated_lockfiles_400() {
    let seed = seed_lockfile();
    let mut rng = Rng(0x5eed_0004);
    let dir = std::env::temp_dir().join(format!("skilllock-fuzzbin-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let skill = dir.join(".opencode/skills/demo");
    fs::create_dir_all(&skill).unwrap();
    fs::write(skill.join("SKILL.md"), "---\nname: demo\n---\nbody\n").unwrap();
    for i in 0..400 {
        let mutated = mutate(&mut rng, &seed);
        fs::write(dir.join("skilllock.lock"), &mutated).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_skilllock"))
            .args(["verify", "--json"])
            .current_dir(&dir)
            .output()
            .unwrap();
        let code = out.status.code().unwrap_or(-1);
        assert!(
            (0..=2).contains(&code),
            "iteration {i}: exit {code}, stderr {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            !String::from_utf8_lossy(&out.stderr).contains("panic"),
            "iteration {i} panicked"
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        let parsed: Result<serde_json::Value, _> = serde_json::from_str(stdout.trim());
        assert!(parsed.is_ok(), "iteration {i}: --json invalid: {stdout}");
    }
    let _ = fs::remove_dir_all(&dir);
}
