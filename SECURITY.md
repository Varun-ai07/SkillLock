# Security policy

## Reporting a vulnerability

Please report vulnerabilities privately to the maintainer (GitHub private
vulnerability reporting on this repository, once public) rather than in a
public issue. Include a reproduction: the skill/lockfile inputs, the exact
command, and the observed vs expected exit code/output. We aim to
acknowledge within 7 days.

## Threat model (summary)

SkillLock pins agent-skill contents by SHA-256, surfaces inferred
permissions, blocks silent changes, and records revocations. It defends
against silent upstream skill changes, known-bad digests, and (with
signing) lockfile tampering. It does not sandbox the agent, judge whether
a skill was safe when first locked, or survive a compromised signing key
or machine. Permission inference is heuristic. See README for the full
model and BUILD_LOG.md for the adversarial test record.

## Supported versions

The latest release only, until 1.0.
