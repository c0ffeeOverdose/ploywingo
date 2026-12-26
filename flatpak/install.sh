#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
id=${1:?missing app ID}
branch=${2:?missing branch}

if [[ ! -s .work/commit || ! -s dist/Ploywingo.flatpak ]]; then
    echo 'Run make flatpak before make install.' >&2
    exit 1
fi
expected=$(cat .work/commit)
if [[ ! $expected =~ ^[0-9a-f]{64}$ ]]; then
    echo 'Invalid build commit. Run make flatpak again.' >&2
    exit 1
fi
(cd dist && sha256sum -c SHA256SUMS)
if current=$(flatpak info --user --show-commit "$id//$branch" 2>/dev/null) && [[ $current == "$expected" ]]; then
    echo "$id//$branch is already up to date."
    exit 0
fi
if ! apps=$(flatpak ps --columns=application); then
    echo 'Cannot check running Flatpak apps. Installation cancelled.' >&2
    exit 1
fi
if grep -Fxq "$id" <<<"$apps"; then
    echo 'Quit Ploywingo and LINE before running make install.' >&2
    exit 1
fi
flatpak install --user --noninteractive --or-update --bundle dist/Ploywingo.flatpak
installed=$(flatpak info --user --show-commit "$id//$branch")
if [[ $installed != "$expected" ]]; then
    echo "Installed commit $installed differs from build $expected." >&2
    exit 1
fi
echo "Installed $id//$branch ($installed)"
