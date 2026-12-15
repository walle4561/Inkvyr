class Inkvyr < Formula
  desc "Publish selected Obsidian notes as a static blog"
  homepage "https://github.com/walle4561/Inkvyr"
  version "0.3.0"
  license "MIT"

  on_macos do
    url "https://github.com/walle4561/Inkvyr/releases/download/v#{version}/inkvyr-aarch64-apple-darwin.tar.gz"
    sha256 "a7deced3baed614a23fab224e2e8e654c41de0802e30c4f9f0cde9ec47a3e08c"
    depends_on arch: :arm64
  end

  on_linux do
    url "https://github.com/walle4561/Inkvyr/releases/download/v#{version}/inkvyr-x86_64-unknown-linux-gnu.tar.gz"
    sha256 "7447dd94e9d0a88b24613e1b0c57be81422609bd3f30bad5978a3e4ea2ed2fe1"
    depends_on arch: :x86_64
  end

  def install
    bin.install "inkvyr"
  end

  test do
    assert_equal "inkvyr #{version}", shell_output("#{bin}/inkvyr --version").strip
  end
end
