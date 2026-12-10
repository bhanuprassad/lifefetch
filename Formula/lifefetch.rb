class Lifefetch < Formula
  desc "Gaming-HUD and neofetch-style CLI that estimates hardware EOL and remaining life"
  homepage "https://github.com/bhanuprassad/lifefetch"
  url "https://github.com/bhanuprassad/lifefetch/archive/refs/tags/v0.2.0.tar.gz"
  sha256 "9966b577735d42656a1e0683b5c3326a090f67e272a36fb0f1d93db0c3debca6"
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
