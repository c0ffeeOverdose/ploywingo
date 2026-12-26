#!/usr/bin/env bash
# Install only into a disposable Flatpak installation. The GNOME platform is a prerequisite.
set -euo pipefail
cd "$(dirname "$0")/.."
id=io.github.c0ffeeoverdose.Ploywingo
sessions=0
if [[ ${1:-} == --sessions ]]; then
    sessions=1
    shift
fi
(cd dist && sha256sum -c SHA256SUMS)
tmp=$(mktemp -d)
trap 'rm -r -- "$tmp"' EXIT
install -m755 .work/launcher-tests "$tmp/launcher-tests"
export TEST_BIN="$tmp/launcher-tests"
export FLATPAK_USER_DIR="$tmp/flatpak"
flatpak --user install --noninteractive --no-deps --no-related --bundle dist/Ploywingo.flatpak
files="$FLATPAK_USER_DIR/app/$id/current/active/files"
grep -Fx 'Name=Ploywingo' "$files/share/applications/$id.desktop"
grep -Fx 'Exec=ploywingo' "$files/share/applications/$id.desktop"
grep -Fx "Icon=$id" "$files/share/applications/$id.desktop"
test -x "$files/bin/ploywingo"
test -x "$files/libexec/show-line.exe.so"
cmp LICENSE "$files/share/licenses/$id/LICENSE"
test -s "$files/share/licenses/$id/rust/gtk4/LICENSE"
for notice in LICENSE AUTHORS libs/capstone/LICENSE.TXT libs/tiff/COPYRIGHT libs/jpeg/LICENSE JPEG-NOTICE; do
    test -s "$files/share/licenses/$id/wine/$notice"
done
cmp data/icons/ploywingo.svg "$files/share/icons/hicolor/scalable/apps/$id.svg"
test -s "$files/share/metainfo/$id.metainfo.xml"
test ! -e "$files/libexec/launcher-tests"
test "$(flatpak info --user --show-commit "$id//alpha")" = "$(cat .work/commit)"
flatpak --user info --show-permissions "$id" >"$tmp/permissions"
awk '
    /^\[Context\]$/ {context++; next}
    /^shared=(ipc;network|network;ipc);?$/ {shared++; next}
    /^sockets=(wayland;x11|x11;wayland);?$/ {sockets++; next}
    /^features=multiarch;?$/ {features++; next}
    /^\[Session Bus Policy\]$/ {bus++; next}
    /^org\.kde\.StatusNotifierWatcher=talk$/ {tray++; next}
    /^\[Environment\]$/ {next}
    /^TMPDIR=\/var\/tmp$/ {tmpdir++; next}
    NF {unexpected++}
    END {exit !(context == 1 && shared == 1 && sockets == 1 && features == 1 && tmpdir == 1 && bus == 1 && tray == 1 && !unexpected)}
' "$tmp/permissions"
run_test_app() {
    flatpak run --user "$@"
}
run_test_app --command=sh "$id" -ec 'test "$TMPDIR" = /var/tmp; df -h /tmp "$TMPDIR"'
mkdir -p "$HOME/.var/app/$id/data"
run_test_app --filesystem="$TEST_BIN:ro" --command="$TEST_BIN" "$id" --ignored ui:: --test-threads=1 | tee "$tmp/gui"
grep -Eq 'test result: ok\. [1-9][0-9]* passed' "$tmp/gui"
run_test_app "$id" --check
run_test_app "$id" --test-wine >"$tmp/wine"
grep '"wine_prefix": "ok"' "$tmp/wine"
grep '"signatures": "ok"' "$tmp/wine"
printf 'invalid' >"$tmp/input"
if run_test_app --unshare=network "$id" --verify --installer - <"$tmp/input" >"$tmp/rejected"; then exit 1; fi
grep '"error": "CHANGED"' "$tmp/rejected"
if run_test_app --nosocket=x11 --nosocket=wayland "$id" --check >"$tmp/hidden"; then exit 1; fi
grep '"error": "DISPLAY"' "$tmp/hidden"
if run_test_app --unshare=network "$id" --verify >"$tmp/offline"; then exit 1; fi
grep '"error": "DOWNLOAD"' "$tmp/offline"
if ((sessions)); then
    bash tests/session-flatpak.sh
fi
if [[ ${1:-} == --online ]]; then
    run_test_app "$id" --verify
    if [[ -n ${2:-} ]]; then
        run_test_app "$id" --verify --installer - <"$2" >"$tmp/local"
        grep '"installer_source": "local"' "$tmp/local"
        grep '"authenticode": "ok"' "$tmp/local"
    fi
fi
