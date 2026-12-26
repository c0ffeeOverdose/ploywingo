#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
command -v desktop-file-install >/dev/null || {
    echo 'Install desktop-file-utils and try again.' >&2
    exit 1
}
bash flatpak/install.sh io.github.c0ffeeoverdose.Ploywingo alpha
bash flatpak/install-folders.sh .
