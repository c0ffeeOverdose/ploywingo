#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
expected="$tmp/expected/ploywingo"
mkdir -p "$expected/third-party" "$tmp/actual"
cp -a src data tests flatpak .github README.md README.th.md README.ja.md README.zh-TW.md \
    CONTRIBUTING.md SECURITY.md \
    LICENSE .gitignore Cargo.toml Cargo.lock Makefile install.sh "$expected/"
cp -a .work/third-party/{wine-11.23,wine-arch-11.23-1,osslsigncode-2.16}.tar.gz \
    "$expected/third-party/"

tar -xzf dist/Ploywingo-source.tar.gz -C "$tmp/actual"
diff -qr --no-dereference "$tmp/expected" "$tmp/actual"

tar -xzf dist/Ploywingo-linux-x86_64.tar.gz -C "$tmp"
bundle="$tmp/Ploywingo"
cmp dist/Ploywingo.flatpak "$bundle/dist/Ploywingo.flatpak"
cmp .work/commit "$bundle/.work/commit"
cmp .work/folders/ploywingo-folders "$bundle/ploywingo-folders"
test -x "$bundle/install.sh"
test -x "$bundle/ploywingo-folders"
(cd "$bundle/dist" && sha256sum -c SHA256SUMS)
export HOME="$tmp/test home" XDG_DATA_HOME="$tmp/test home/.local/share"
mkdir -p "$tmp/bin"
printf '#!/bin/sh\ncat .work/commit\n' > "$tmp/bin/flatpak"
chmod +x "$tmp/bin/flatpak"
export PATH="$tmp/bin:$PATH"
"$bundle/install.sh"
cmp "$bundle/ploywingo-folders" "$HOME/.local/bin/ploywingo-folders"
desktop-file-validate "$XDG_DATA_HOME/applications/io.github.c0ffeeoverdose.Ploywingo.Folders.desktop"
printf broken >> "$bundle/ploywingo-folders"
if "$bundle/install.sh" >/dev/null 2>&1; then
    echo "Installer accepted a modified folder helper" >&2
    exit 1
fi
