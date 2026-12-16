class Inkvyr < Formula
  desc "Publish selected Obsidian notes as a static blog"
  homepage "https://github.com/walle4561/Inkvyr"
  version "0.3.5"
  license "MIT"

  on_macos do
    url "https://github.com/walle4561/Inkvyr/releases/download/v#{version}/inkvyr-aarch64-apple-darwin.tar.gz"
    sha256 "0ed165c0bdba38d4a26714cbc71f8c6c568d7852b557f77de1d65fe0978941b2"
    depends_on arch: :arm64
  end

  on_linux do
    url "https://github.com/walle4561/Inkvyr/releases/download/v#{version}/inkvyr-x86_64-unknown-linux-gnu.tar.gz"
    sha256 "4034a5e38e13211bc85c9c6b1046a2917ded9b232269c303cf8449deecf713b7"
    depends_on arch: :x86_64
  end

  def install
    bin.install "inkvyr"
  end

  test do
    assert_equal "inkvyr #{version}", shell_output("#{bin}/inkvyr --version").strip
  end
end
