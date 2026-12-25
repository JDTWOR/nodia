#!/bin/sh
# Installs the latest Nodia binary. Set NODIA_DIR to change the folder.
set -eu

main() {
  dir=${NODIA_DIR:-$HOME/.local/bin}
  case "$(uname -s)" in
    Linux) system=unknown-linux-musl ;;
    Darwin) system=apple-darwin ;;
    *) fail "unsupported system: $(uname -s)" ;;
  esac
  case "$(uname -m)" in
    x86_64 | amd64) arch=x86_64 ;;
    aarch64 | arm64) arch=aarch64 ;;
    *) fail "unsupported architecture: $(uname -m)" ;;
  esac
  file=nodia-$arch-$system.tar.gz
  url=https://github.com/JDTWOR/nodia/releases/latest/download/$file

  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  curl -fsSL -o "$tmp/$file" "$url" || fail "could not download $url"
  curl -fsSL -o "$tmp/$file.sha256" "$url.sha256" || fail "could not download $url.sha256"
  if command -v sha256sum >/dev/null; then check=sha256sum; else check="shasum -a 256"; fi
  (cd "$tmp" && $check -c "$file.sha256" >/dev/null) || fail "checksum mismatch, nothing was installed"

  tar -xzf "$tmp/$file" -C "$tmp" nodia
  mkdir -p "$dir"
  # mv replaces the file even if an older nodia is running.
  mv -f "$tmp/nodia" "$dir/nodia"
  echo "Installed $("$dir/nodia" --version) in $dir"
  case ":$PATH:" in
    *":$dir:"*) ;;
    *) echo "Add it to your PATH: export PATH=\"$dir:\$PATH\"" ;;
  esac
}

fail() {
  echo "error: $1" >&2
  exit 1
}

# Everything runs from a function so a cut download does nothing.
main
