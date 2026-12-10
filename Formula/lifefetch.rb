class Lifefetch < Formula
  desc "Gaming-HUD and neofetch-style CLI that estimates hardware EOL and remaining life"
  homepage "https://github.com/bhanuprassad/lifefetch"
  url "https://github.com/bhanuprassad/lifefetch/archive/refs/tags/v0.2.2.tar.gz"
  sha256 "2190297655df26a2f1a5fe8fa08dbe243ae3fe76f2e5c53270cb3a6a82068ea8"
  license "MIT"
  head "https://github.com/bhanuprassad/lifefetch.git", branch: "main"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_match "lifefetch #{version}", shell_output("#{bin}/lifefetch --version")
    json_out = shell_output("#{bin}/lifefetch --json")
    assert_match "\"system_eol\"", json_out
  end
end
