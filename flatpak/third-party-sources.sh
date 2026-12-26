#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p .work/third-party
cd .work/third-party

fetch() {
    local name=$1 digest=$2 url=$3
    if ! echo "$digest  $name" | sha256sum --check --status 2>/dev/null; then
        curl -q --fail --location --proto '=https' --retry 2 --max-time 300 \
            --output "$name.part" "$url"
        echo "$digest  $name.part" | sha256sum --check
        mv "$name.part" "$name"
    fi
}

fetch wine-11.23.tar.gz 8e44c3759cf8eaf123f18b447c42afa198ffa674033408717f65f54e2ad177a6 \
    https://codeload.github.com/wine-mirror/wine/tar.gz/refs/tags/wine-11.23
fetch wine-arch-11.23-1.tar.gz fc7dc73c44ecbca08bfd03bc0e928aa13316bfc315aea86de080bded0f357287 \
    https://gitlab.archlinux.org/archlinux/packaging/packages/wine/-/archive/11.23-1/wine-11.23-1.tar.gz
fetch osslsigncode-2.16.tar.gz c8fce7cdb0f1643d98a6689cb3106fda8265f17014fd7912856c9473f9b141a7 \
    https://github.com/mtrojnar/osslsigncode/archive/2.16.tar.gz
