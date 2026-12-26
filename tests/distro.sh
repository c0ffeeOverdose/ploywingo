#!/usr/bin/env bash
# Run the source tests in a disposable distribution without mounting the checkout.
set -euo pipefail
cd "$(dirname "$0")/.."
case ${1:-} in
    debian) image=docker.io/library/debian:bookworm-slim ;;
    ubuntu) image=docker.io/library/ubuntu:24.04 ;;
    fedora) image=registry.fedoraproject.org/fedora:latest ;;
    arch) image=docker.io/library/archlinux:base ;;
    *) echo "Usage: bash tests/distro.sh {debian|ubuntu|fedora|arch}" >&2; exit 2 ;;
esac
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
mkdir "$tmp/.cargo"
cargo vendor --locked "$tmp/vendor" > "$tmp/.cargo/config.toml" 2>"$tmp/vendor.log" || {
    tail -20 "$tmp/vendor.log" >&2
    exit 1
}
tar cf - Cargo.toml Cargo.lock src tests data flatpak install.sh -C "$tmp" .cargo |
    podman run --rm -i -v "$(rustc --print sysroot):/opt/rust:ro" -v "$tmp/vendor:$tmp/vendor:ro" "$image" bash -euc '
        source /etc/os-release
        echo "$PRETTY_NAME"
        case $ID in
            ubuntu|debian)
                apt-get -qq update
                apt-get -qq install -y --no-install-recommends gcc libc6-dev desktop-file-utils ;;
            fedora) dnf -qy install gcc desktop-file-utils tar gzip diffutils findutils ;;
            arch) pacman -Syu --needed --noconfirm gcc desktop-file-utils tar gzip diffutils findutils ;;
            *) exit 2 ;;
        esac </dev/null
        mkdir /src
        cd /src
        tar xf -
        export PATH="/opt/rust/bin:$PATH" CARGO_NET_OFFLINE=true
        rustc --version
        bash tests/check.sh'
