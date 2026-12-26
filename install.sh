#!/usr/bin/env bash
set -euo pipefail

repo=c0ffeeOverdose/ploywingo-line-for-linux

release_tag() {
    if [[ -n ${PLOYWINGO_VERSION:-} ]]; then
        printf '%s\n' "$PLOYWINGO_VERSION"
        return
    fi
    local json tag
    if json=$(curl -fsSL --proto '=https' --tlsv1.2 --max-time 30 \
        "https://api.github.com/repos/$repo/releases?per_page=1" 2>/dev/null); then
        tag=$(printf '%s\n' "$json" | sed -n 's/^[[:space:]]*"tag_name": "\([^"]*\)".*/\1/p' | head -n1)
        if [[ -n $tag ]]; then
            printf '%s\n' "$tag"
            return
        fi
    fi
    curl -fsSL --proto '=https' --tlsv1.2 --max-time 30 \
        "https://github.com/$repo/releases.atom" |
        sed -n "s#.*href=\"https://github.com/$repo/releases/tag/\([^\"]*\)\".*#\1#p" |
        head -n1
}

if [[ $(uname -m) != x86_64 ]]; then
    echo 'Ploywingo requires x86_64 Linux.' >&2
    exit 1
fi
for tool in curl tar sha256sum flatpak desktop-file-install; do
    command -v "$tool" >/dev/null || {
        echo "Missing required command: $tool" >&2
        exit 1
    }
done

tag=$(release_tag)
if [[ ! $tag =~ ^v[0-9][0-9A-Za-z._-]*$ ]]; then
    echo 'Could not determine the latest Ploywingo release.' >&2
    exit 1
fi

tmp=$(mktemp -d "${TMPDIR:-/tmp}/ploywingo-install.XXXXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
base="https://github.com/$repo/releases/download/$tag"
echo "Downloading Ploywingo $tag…"
curl -fsSL --proto '=https' --tlsv1.2 --retry 2 \
    "$base/Ploywingo-linux-x86_64.tar.gz" -o "$tmp/Ploywingo-linux-x86_64.tar.gz"
curl -fsSL --proto '=https' --tlsv1.2 --retry 2 "$base/SHA256SUMS" -o "$tmp/SHA256SUMS"
(cd "$tmp" && grep ' Ploywingo-linux-x86_64.tar.gz$' SHA256SUMS | sha256sum -c -)
tar -xzf "$tmp/Ploywingo-linux-x86_64.tar.gz" -C "$tmp"
bash "$tmp/Ploywingo/install.sh"
