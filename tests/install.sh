#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
mkdir -p "$tmp"/{flatpak,bin,dist,.work}
cp flatpak/install.sh "$tmp/flatpak/"
cd "$tmp"
export PATH="$tmp/bin:$PATH" id=io.github.c0ffeeoverdose.Ploywingo
printf -v commit '%064d' 1
export commit
cat > bin/flatpak <<'EOF'
#!/usr/bin/env bash
set -eu
case $1 in
    ps)
        [[ $scenario != unavailable ]] || exit 1
        echo "$id.Other"
        if [[ $scenario == running ]]; then echo "$id"; fi ;;
    install)
        [[ "$*" == 'install --user --noninteractive --or-update --bundle dist/Ploywingo.flatpak' ]]
        touch installed
        if [[ $scenario == update ]]; then touch updated; fi ;;
    info)
        [[ "$*" == "info --user --show-commit $id//alpha" ]]
        if [[ $scenario == current ]]; then echo "$commit"; exit 0; fi
        if [[ ! -e installed ]]; then
            if [[ $scenario == update ]]; then echo old; exit 0; fi
            exit 1
        fi
        if [[ $scenario == mismatch ]]; then echo old
        elif [[ $scenario == update && ! -e updated ]]; then echo old
        else echo "$commit"; fi ;;
    *) exit 2 ;;
esac
EOF
chmod +x bin/flatpak

check() {
    export scenario=$1
    local status=0
    rm -f installed updated
    bash flatpak/install.sh "$id" alpha >log 2>&1 || status=$?
    if [[ -e installed ]]; then status+=:installed; fi
    if [[ $status != "$2" ]]; then
        cat log >&2
        echo "$scenario: expected $2, got $status" >&2
        exit 1
    fi
}

check missing 1
echo bundle > dist/Ploywingo.flatpak
(cd dist && sha256sum Ploywingo.flatpak > SHA256SUMS)
echo invalid > .work/commit
check invalid 1
echo "$commit" > .work/commit
check current 0
check unavailable 1
check running 1
check mismatch 1:installed
check stopped 0:installed
check update 0:installed
echo altered >> dist/Ploywingo.flatpak
check corrupted 1
