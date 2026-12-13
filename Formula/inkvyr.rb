class Inkvyr < Formula
  desc "Publish selected Obsidian notes as a static blog"
  homepage "https://github.com/walle4561/Inkvyr"
  version "0.1.0"
  license "MIT"

  on_macos do
    url "https://github.com/walle4561/Inkvyr/releases/download/v#{version}/inkvyr-aarch64-apple-darwin.tar.gz"
    sha256 "2eb2232ab7efd7fa6c0ffa4dfe58effdcfb64f0a2bb4af1b2aba10c635e10c01"
    depends_on arch: :arm64
  end

  on_linux do
    url "https://github.com/walle4561/Inkvyr/releases/download/v#{version}/inkvyr-x86_64-unknown-linux-gnu.tar.gz"
    sha256 "9bce46af08442afa5cf06579092ff8801ed8e51623faa3fd8cb34894e6e5769f"
    depends_on arch: :x86_64
  end

  def install
    bin.install "inkvyr"
  end

  test do
    assert_equal "inkvyr #{version}", shell_output("#{bin}/inkvyr --version").strip
  end
end
