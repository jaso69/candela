#!/usr/bin/env bash
# dist/candela-VERSIÓN-1.fcNN.x86_64.rpm, compilado en un contenedor de Fedora.
#
#   scripts/rpm.sh          # para Fedora 44 y siguientes
#   scripts/rpm.sh 45       # compilado en otra
#   sudo dnf install ./dist/candela-VERSIÓN-1.fc44.x86_64.rpm
set -euo pipefail
cd "$(dirname "$0")/.."
[ "${1:-}" = --dentro ] || exec scripts/contenedor.sh fedora "${1:-44}" scripts/rpm.sh

version=$(scripts/version.sh)
top=$CARGO_TARGET_DIR/rpm
rm -rf "$top"
mkdir -p "$top" dist
scripts/instalar-en.sh "$top/stage"
desktop-file-validate "$top/stage/usr/share/applications/candela.desktop"
appstream-util validate-relax --nonet "$top/stage/usr/share/metainfo/io.github.jaso69.candela.metainfo.xml"
cp LICENSE "$top/"

# Las bibliotecas enlazadas las deduce rpmbuild; las que se cargan en marcha van a mano.
cat > "$top/candela.spec" <<EOF
%global debug_package %{nil}
%global __strip /bin/true
Name:           candela
Version:        $version
Release:        1%{?dist}
Summary:        DMX lighting console
Summary(es):    Mesa de luces DMX
License:        GPL-3.0-or-later
URL:            https://github.com/jaso69/candela
Requires:       libglvnd-egl libglvnd-glx libwayland-client libwayland-egl libwayland-cursor
Requires:       libxkbcommon libxkbcommon-x11 libX11 libX11-xcb libXcursor libXi hicolor-icon-theme

%description
Candela controls stage lights over Art-Net, sACN and USB interfaces: scenes,
cue list, effects, moving heads and MIDI controllers.

%description -l es
Candela maneja focos por Art-Net, sACN e interfaces USB: escenas, cuelist,
efectos, cabezas móviles y controladores MIDI.

%install
cp -a $top/stage/. %{buildroot}/
install -Dm644 $top/LICENSE %{buildroot}/usr/share/licenses/candela/LICENSE

%files
%license /usr/share/licenses/candela/LICENSE
%doc /usr/share/doc/candela
/usr/bin/candela
/usr/lib/udev/rules.d/60-candela.rules
/usr/share/applications/candela.desktop
/usr/share/icons/hicolor/scalable/apps/candela.svg
/usr/share/metainfo/io.github.jaso69.candela.metainfo.xml
EOF
rpmbuild -bb --quiet --define "_topdir $top" "$top/candela.spec"
for f in "$top"/RPMS/*/*.rpm; do
    cp "$f" dist/
    echo "dist/$(basename "$f"): $(du -h "$f" | cut -f1)"
done
