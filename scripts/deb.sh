#!/usr/bin/env bash
# dist/candela_VERSIÓN_amd64.deb, compilado en un contenedor de Ubuntu. Sirve para esa
# versión de Ubuntu y las siguientes.
#
#   scripts/deb.sh          # para Ubuntu 26.04
#   sudo apt install ./dist/candela_VERSIÓN_amd64.deb
set -euo pipefail
cd "$(dirname "$0")/.."
[ "${1:-}" = --dentro ] || exec scripts/contenedor.sh ubuntu "${1:-26.04}" scripts/deb.sh

version=$(scripts/version.sh)
arch=$(dpkg --print-architecture)
work=$CARGO_TARGET_DIR/deb
root=$work/candela
rm -rf "$work"
scripts/instalar-en.sh "$root"

cat > "$root/usr/share/doc/candela/copyright" <<EOF
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: Candela
Source: https://github.com/jaso69/candela

Files: *
Copyright: 2026 jaso69
License: GPL-3.0+
 El texto completo está en /usr/share/common-licenses/GPL-3.
 Las bibliotecas incluidas, en licencias-de-terceros.txt.
EOF

# Las bibliotecas enlazadas las deduce dpkg-shlibdeps; las que se cargan en marcha van a mano.
mkdir -p "$work/shlibs/debian"
printf 'Source: candela\n\nPackage: candela\nArchitecture: any\n' > "$work/shlibs/debian/control"
libs=$(cd "$work/shlibs" && dpkg-shlibdeps -O ../candela/usr/bin/candela | sed -n 's/^shlibs:Depends=//p')

mkdir -p "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<EOF
Package: candela
Version: $version
Architecture: $arch
Maintainer: jaso69 <47602096+jaso69@users.noreply.github.com>
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: $libs, libegl1, libgl1, libwayland-client0, libwayland-egl1, libwayland-cursor0, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libx11-xcb1, libxcursor1, libxi6
Section: misc
Priority: optional
Homepage: https://github.com/jaso69/candela
Description: DMX lighting console
 Candela controls stage lights over Art-Net, sACN and USB interfaces: scenes,
 cue list, effects, moving heads and MIDI controllers.
 .
 Candela maneja focos por Art-Net, sACN e interfaces USB: escenas, cuelist,
 efectos, cabezas móviles y controladores MIDI.
EOF
(cd "$root" && find usr -type f -print0 | sort -z | xargs -0 md5sum) > "$root/DEBIAN/md5sums"
chmod -R u=rwX,go=rX "$root"
mkdir -p dist
out=dist/candela_${version}_$arch.deb
dpkg-deb --root-owner-group --build "$root" "$out" >/dev/null
echo "$out: $(du -h "$out" | cut -f1)"
