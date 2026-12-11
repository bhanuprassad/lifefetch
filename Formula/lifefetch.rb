class Lifefetch < Formula
  desc "Gaming-HUD and neofetch-style CLI that estimates hardware EOL and remaining life"
  homepage "https://github.com/bhanuprassad/lifefetch"
  url "https://github.com/bhanuprassad/lifefetch/archive/refs/tags/v0.2.4.tar.gz"
  sha256 "9b5c77bc5d3371be50321fab4f6b7d5b1ef1cb45b1e100620df8308dedbc1474"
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
