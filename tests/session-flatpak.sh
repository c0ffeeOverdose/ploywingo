#!/usr/bin/env bash
# Exercise the installed launcher across two sandboxes without opening LINE.
set -euo pipefail
id=io.github.c0ffeeoverdose.Ploywingo
root=$(mktemp -d "$HOME/.var/app/$id/data/session-test-XXXXXXXX")
prefix="$root/standard-wine"
run() {
    timeout 240 flatpak run --user --unshare=network "${@:2}" --filesystem="$TEST_BIN:ro" --env=TEST_BIN="$TEST_BIN" \
        --env=WINEPREFIX="$prefix" --env=WINEDEBUG=-all \
        --env='WINEDLLOVERRIDES=winemenubuilder.exe,mscoree,mshtml=' \
        --env=FONTCONFIG_FILE=/app/share/ploywingo/fonts.conf \
        --command=sh "$id//alpha" -ec 'if test -n "$DISPLAY"; then unset WAYLAND_DISPLAY; fi
        umask 077
        export XDG_DATA_HOME="${WINEPREFIX%/standard-wine}"
        test "$XDG_DATA_HOME" = "$2"
        exec sh -ec "$1"' sh "$1" "$root"
}
run 'mkdir "$WINEPREFIX"
timeout 60 wineboot -i
wine notepad.exe &
child=$!
while ! grep -ixq notepad.exe /proc/*/comm 2>/dev/null; do kill -0 "$child"; sleep .1; done
touch "$XDG_DATA_HOME/ready"
while ! test -f "$XDG_DATA_HOME/done"; do sleep .2; done
wineboot -e
wineserver -w' &
owner=$!
cleanup() {
    touch "$root/done"
    if wait "$owner"; then rm -rf -- "$root"; else echo "Retained $root" >&2; fi
}
trap cleanup EXIT
while ! test -f "$root/ready"; do kill -0 "$owner"; sleep .2; done
run '"$TEST_BIN" --ignored --exact launcher::tests::session_busy' | tee "$root/busy.log"
grep -Fq '1 passed' "$root/busy.log"
touch "$root/done"
wait "$owner"
trap - EXIT
run '"$TEST_BIN" --ignored --exact launcher::tests::windows_file_dialog_setting' | tee "$root/dialog.log"
grep -Fq '1 passed' "$root/dialog.log"
(
    export XDG_CONFIG_HOME
    XDG_CONFIG_HOME=$(mktemp -d "$HOME/ploywingo-folders-XXXXXXXX")
    trap 'rm -rf -- "$XDG_CONFIG_HOME"' EXIT
    mkdir "$XDG_CONFIG_HOME/Docs" "$XDG_CONFIG_HOME/Save"
    printf sample > "$XDG_CONFIG_HOME/Docs/input"
    printf 'XDG_DOCUMENTS_DIR="%s/Docs"\nXDG_DOWNLOAD_DIR="%s/Save"\n' \
        "$XDG_CONFIG_HOME" "$XDG_CONFIG_HOME" > "$XDG_CONFIG_HOME/user-dirs.dirs"
    run '"$TEST_BIN" --ignored --exact launcher::tests::shared_folders; wineserver -w' \
        --filesystem=xdg-documents:ro --filesystem=xdg-download
    cmp "$XDG_CONFIG_HOME/Docs/input" "$XDG_CONFIG_HOME/Save/result"
    run '"$TEST_BIN" --ignored --exact launcher::tests::shared_folders; wineserver -w' \
        --nofilesystem=xdg-download --nofilesystem=xdg-documents --env=EXPECT_DISABLED=1 | tee "$root/disconnect.log"
    grep -Fq '1 passed' "$root/disconnect.log"
)
run '"$TEST_BIN" --ignored --exact launcher::tests::session_shutdown --nocapture' | tee "$root/shutdown.log"
grep -Fq '1 passed' "$root/shutdown.log"
rm -rf -- "$root"
