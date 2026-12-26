#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
for script in install.sh flatpak/*.sh tests/*.sh; do
    bash -n "$script"
done
desktop-file-validate data/app.desktop
cargo test --locked --no-default-features
bash tests/install.sh
