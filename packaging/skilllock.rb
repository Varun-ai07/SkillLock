# Homebrew formula draft — not published. Fill in the real repo URL and
# release checksums (from SHA256SUMS.txt) before submitting to a tap.
class Skilllock < Formula
  desc "Signed lockfile for AI agent skills: pin, verify, audit, revoke"
  homepage "https://github.com/Varun-ai07/SkillLock"
  version "0.3.0"
  license "Apache-2.0"

  on_macos do
    on_arm do
      url "https://github.com/Varun-ai07/SkillLock/releases/download/v#{version}/skilllock-macos-arm64"
      sha256 "REPLACE_WITH_RELEASE_CHECKSUM"
    end
    on_intel do
      url "https://github.com/Varun-ai07/SkillLock/releases/download/v#{version}/skilllock-macos-x86_64"
      sha256 "REPLACE_WITH_RELEASE_CHECKSUM"
    end
  end
  on_linux do
    url "https://github.com/Varun-ai07/SkillLock/releases/download/v#{version}/skilllock-linux-x86_64"
    sha256 "REPLACE_WITH_RELEASE_CHECKSUM"
  end

  def install
    bin.install Dir["skilllock-*"].first => "skilllock"
  end

  test do
    assert_match "skilllock #{version}", shell_output("#{bin}/skilllock --version")
  end
end
