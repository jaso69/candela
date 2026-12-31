#!/usr/bin/env bash
# Compila y deja en una carpeta lo que llevan los dos paquetes. Lo usan deb.sh y rpm.sh.
#
#   scripts/instalar-en.sh CARPETA
set -euo pipefail
root=$(realpath -m "$1")
cd "$(dirname "$0")/.."
cargo build --release --locked -p candela-ui
install -Dm755 "${CARGO_TARGET_DIR:-target}/release/candela" "$root/usr/bin/candela"
strip "$root/usr/bin/candela"
install -Dm644 empaquetado/candela.desktop -t "$root/usr/share/applications"
install -Dm644 empaquetado/candela.svg -t "$root/usr/share/icons/hicolor/scalable/apps"
install -Dm644 empaquetado/io.github.jaso69.candela.metainfo.xml -t "$root/usr/share/metainfo"
install -Dm644 empaquetado/60-candela.rules -t "$root/usr/lib/udev/rules.d"
install -Dm644 crates/nucleo/datos/LICENCIAS "$root/usr/share/doc/candela/licencias-de-la-biblioteca-de-aparatos.txt"
install -Dm644 README.md -t "$root/usr/share/doc/candela"
python3 scripts/licencias.py > "$root/usr/share/doc/candela/licencias-de-terceros.txt"
