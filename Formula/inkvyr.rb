class Inkvyr < Formula
  desc "Publish selected Obsidian notes as a static blog"
  homepage "https://github.com/walle4561/Inkvyr"
  version "0.3.2"
  license "MIT"

  on_macos do
    url "https://github.com/walle4561/Inkvyr/releases/download/v#{version}/inkvyr-aarch64-apple-darwin.tar.gz"
    sha256 "d2e7ebce7f36e823da55dd632139b2b99043b9d5015d1e9a469aa69c8399c606"
    depends_on arch: :arm64
  end

  on_linux do
    url "https://github.com/walle4561/Inkvyr/releases/download/v#{version}/inkvyr-x86_64-unknown-linux-gnu.tar.gz"
    sha256 "67238ed1e0ac6bd8aff129ea084ebff987aa98565e298b50ee617e6dcaa7ffb0"
    depends_on arch: :x86_64
  end

  def install
    bin.install "inkvyr"
  end

  test do
    assert_equal "inkvyr #{version}", shell_output("#{bin}/inkvyr --version").strip
  end
end
