#!/usr/bin/env python3
"""Generate an SPDX 2.3 SBOM for SkillLock's shipped (normal) dependencies
from Cargo.lock + `cargo tree`. Dev-dependencies are excluded."""
import json, pathlib, re, subprocess, sys

root = pathlib.Path(__file__).resolve().parent.parent
tree = subprocess.run(
    ["cargo", "tree", "--locked", "--edges", "normal", "--prefix", "none",
     "--format", "{p}"],
    cwd=root, capture_output=True, text=True, check=True).stdout
shipped = set()
for line in tree.splitlines():
    m = re.match(r"(\S+) v(\S+)", line.strip())
    if m:
        shipped.add((m.group(1), m.group(2)))
lock = (root / "Cargo.lock").read_text()
pkgs = re.findall(
    r'\[\[package\]\]\nname = "([^"]+)"\nversion = "([^"]+)"'
    r'(?:\nsource = "[^"]+")?(?:\nchecksum = "([^"]+)")?', lock)
packages = []
for name, version, checksum in pkgs:
    if (name, version) not in shipped:
        continue
    pkg = {"name": name, "SPDXID": f"SPDXRef-Package-{name}",
           "versionInfo": version, "downloadLocation": "NOASSERTION"}
    if checksum:
        pkg["checksums"] = [{"algorithm": "SHA256", "checksumValue": checksum}]
    packages.append(pkg)
sbom = {
    "spdxVersion": "SPDX-2.3", "dataLicense": "CC0-1.0",
    "SPDXID": "SPDXRef-DOCUMENT", "name": "skilllock",
    "documentNamespace": "https://skilllock.dev/sbom/skilllock",
    "creationInfo": {"created": "1970-01-01T00:00:00Z",
                     "creators": ["Tool: skilllock-make-sbom"]},
    "packages": packages,
}
out = root / "packaging" / "skilllock-sbom.spdx.json"
out.write_text(json.dumps(sbom, indent=2) + "\n")
print(f"SBOM: {len(packages)} shipped packages -> {out}")
