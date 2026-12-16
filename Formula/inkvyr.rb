class Inkvyr < Formula
  desc "Publish selected Obsidian notes as a static blog"
  homepage "https://github.com/walle4561/Inkvyr"
  version "0.3.3"
  license "MIT"

  on_macos do
    url "https://github.com/walle4561/Inkvyr/releases/download/v#{version}/inkvyr-aarch64-apple-darwin.tar.gz"
    sha256 "4cd310e92ef6f783b5712726aa5623962db7bc2cf3234b3b6470118da966d9eb"
    depends_on arch: :arm64
  end

  on_linux do
    url "https://github.com/walle4561/Inkvyr/releases/download/v#{version}/inkvyr-x86_64-unknown-linux-gnu.tar.gz"
    sha256 "ac0272de00fbc2d2bad805ca66c065ef2be9cbec7c819a4aa5a42215de094f1d"
    depends_on arch: :x86_64
  end

  def install
    bin.install "inkvyr"
  end

  test do
    assert_equal "inkvyr #{version}", shell_output("#{bin}/inkvyr --version").strip
  end
end
