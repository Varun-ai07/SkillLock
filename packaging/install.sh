#!/bin/sh
# SkillLock installer — downloads a release binary AND verifies its
# SHA-256 against the release SHA256SUMS.txt before installing.
# Never pipe this script from the network without reading it first;
# the checksum verification below is the point.
set -eu
REPO="${SKILLLOCK_REPO:-Varun-ai07/SkillLock}"   # set to the real GitHub repo
VERSION="${SKILLLOCK_VERSION:-latest}"
INSTALL_DIR="${SKILLLOCK_INSTALL_DIR:-$HOME/.local/bin}"
# Optional mirror/testing override, e.g. SKILLLOCK_BASE_URL=file:///path/to/dist
BASE_URL="${SKILLLOCK_BASE_URL:-}"

case "$REPO" in
  OWNER/*)
    if [ -z "$BASE_URL" ]; then
      echo "REPO is still the OWNER placeholder; set SKILLLOCK_REPO=<owner>/skilllock" >&2
      exit 1
    fi
    ;;
esac

os="$(uname -s)"; arch="$(uname -m)"
case "$os/$arch" in
  Linux/x86_64)   asset="skilllock-linux-x86_64" ;;
  Darwin/arm64)   asset="skilllock-macos-arm64" ;;
  Darwin/x86_64)  asset="skilllock-macos-x86_64" ;;
  *) echo "unsupported platform $os/$arch; build from source: cargo install --path ." >&2; exit 1 ;;
esac

if [ -n "$BASE_URL" ]; then
  base="$BASE_URL"
elif [ "$VERSION" = "latest" ]; then
  base="https://github.com/$REPO/releases/latest/download"
else
  base="https://github.com/$REPO/releases/download/$VERSION"
fi

tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
echo "Downloading $asset from $base"
curl -fsSL "$base/$asset" -o "$tmp/$asset"
curl -fsSL "$base/SHA256SUMS.txt" -o "$tmp/SHA256SUMS.txt"

expected="$(grep "  $asset\$" "$tmp/SHA256SUMS.txt" | awk '{print $1}')"
if [ -z "$expected" ]; then
  echo "no checksum for $asset in SHA256SUMS.txt; refusing to install" >&2; exit 1
fi
if command -v sha256sum >/dev/null 2>&1; then
  actual="$(sha256sum "$tmp/$asset" | awk '{print $1}')"
else
  actual="$(shasum -a 256 "$tmp/$asset" | awk '{print $1}')"
fi
if [ "$actual" != "$expected" ]; then
  echo "CHECKSUM MISMATCH for $asset" >&2
  echo "  expected $expected" >&2
  echo "  actual   $actual" >&2
  exit 1
fi
echo "Checksum verified: $actual"
mkdir -p "$INSTALL_DIR"
install -m 0755 "$tmp/$asset" "$INSTALL_DIR/skilllock"
echo "Installed $INSTALL_DIR/skilllock"
"$INSTALL_DIR/skilllock" --version
