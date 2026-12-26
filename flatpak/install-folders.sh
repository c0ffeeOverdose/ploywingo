#!/usr/bin/env bash
set -euo pipefail
src=${1:?missing settings directory}
app=io.github.c0ffeeoverdose.Ploywingo.Folders.desktop
bin="$HOME/.local/bin/ploywingo-folders"
dest="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
install -Dm755 "$src/ploywingo-folders" "$bin"
desktop-file-install --dir="$dest" --set-key=Exec --set-value="\"$bin\"" "$src/$app"
