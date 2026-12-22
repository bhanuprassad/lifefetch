class Lifefetch < Formula
  desc "Terminal HUD for hardware era, gaming and local LLM fit"
  homepage "https://github.com/bhanuprassad/lifefetch"
  url "https://github.com/bhanuprassad/lifefetch/archive/refs/tags/v0.2.6.tar.gz"
  sha256 "7364231d08bf20d737b6a9d2486e628652459d773285fd3a51fec8817e9ce7ea"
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
