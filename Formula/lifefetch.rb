class Lifefetch < Formula
  desc "Terminal HUD for hardware era, gaming and local LLM fit"
  homepage "https://github.com/bhanuprassad/lifefetch"
  url "https://github.com/bhanuprassad/lifefetch/archive/refs/tags/v0.2.5.tar.gz"
  sha256 "0f3bcb68da9bcf4c7a64ce7d39634acb458c6e35122ba26be42ac11f22bf31a8"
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
