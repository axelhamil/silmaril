# The version and the checksums are written by tooling/ci/update-packages.sh after each release.
class Silmaril < Formula
  desc "Real-time upscaling and neural rendering for the videos on your screen"
  homepage "https://github.com/axelhamil/silmaril"
  version "0.0.0"
  license "MIT"

  on_macos do
    url "https://github.com/axelhamil/silmaril/releases/download/v0.0.0/silmaril-macos-universal.tar.gz"
    sha256 "0000000000000000000000000000000000000000000000000000000000000000"

    depends_on macos: :ventura
  end

  on_linux do
    url "https://github.com/axelhamil/silmaril/releases/download/v0.0.0/silmaril-linux-x86_64.tar.gz"
    sha256 "0000000000000000000000000000000000000000000000000000000000000000"

    depends_on arch: :x86_64
  end

  def install
    if OS.mac?
      prefix.install "Silmaril.app"
      bin.install_symlink prefix/"Silmaril.app/Contents/MacOS/silmaril"
    else
      prefix.install "bin", "share"
    end
  end

  def caveats
    on_macos do
      <<~EOS
        To find Silmaril in Spotlight and Launchpad:
          mkdir -p ~/Applications && ln -sfn #{opt_prefix}/Silmaril.app ~/Applications/Silmaril.app

        The first run asks for the Screen Recording permission.
      EOS
    end
  end

  test do
    system bin/"silmaril", "--version"
  end
end
