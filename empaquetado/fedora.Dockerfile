# Lo necesario para compilar Candela y su .rpm (lo usa scripts/rpm.sh).
ARG VERSION=44
FROM registry.fedoraproject.org/fedora:${VERSION}
RUN dnf -y --setopt=install_weak_deps=False install cargo rust gcc alsa-lib-devel pkgconf-pkg-config rpm-build python3 desktop-file-utils libappstream-glib \
 && dnf clean all && cargo --version
