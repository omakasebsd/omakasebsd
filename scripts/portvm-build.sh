#!/bin/sh
#
# Runs as root on the machine that builds the ports for the package
# repository ("repo.sh build"). Prepares it and builds all ports in ports/;
# progress goes to /home/build.log. To build on the machine you work on, as
# a normal user, see ports.sh.
#
# Dependencies that the OpenBSD ports tree has are installed as packages, so
# only our own ports are compiled.

set -eu

REL=$(uname -r)
OSREV=$(echo "$REL" | tr -d .)
MIRROR=$(cat /etc/installurl)

# In dependency order.
PORTS="devel/glaze wayland/hyprwayland-scanner wayland/hyprutils
    wayland/hyprlang wayland/hyprland-protocols wayland/hyprcursor
    wayland/hyprgraphics wayland/hyprwire wayland/aquamarine wayland/hyprland
    wayland/quickshell wayland/omarchy devel/crush www/omakasebsd-firefox"

DEPS="cmake ninja abseil-cpp cairo e2fsprogs epoll-shim giflib
    glslang go hwdata jpeg lcms2 libcanberra libdisplay-info libei libffi
    libheif libinotify libinput-openbsd libjxl libmagic librsvg
    libudev-openbsd libwebp libxkbcommon libzip lua%5.5 muparser pango png
    pugixml re2 readline seatd spirv-tools tomlplusplus udis86 unzip-- wayland
    wayland-protocols xcb-util-errors xwayland cli11 glib2 pipewire polkit
    qt6-qtbase qt6-qtdeclarative qt6-qtshadertools qt6-qtsvg qt6-qttools
    qt6-qtwayland vulkan-headers firefox"

step() {
	echo "=== $(date +%H:%M:%S) $*"
}

if [ ! -f /usr/ports/Makefile ]; then
	step "ports tree"
	cd /home
	ftp -V -o ports.tar.gz "$MIRROR/$REL/ports.tar.gz"
	ftp -V -o SHA256.sig "$MIRROR/$REL/SHA256.sig"
	signify -C -q -p "/etc/signify/openbsd-$OSREV-base.pub" -x SHA256.sig \
	    ports.tar.gz
	tar xzf ports.tar.gz -C /usr
	rm ports.tar.gz SHA256.sig
fi

# /home is the only partition with room for the build.
MARK="# written by OmakaseBSD portvm-build.sh"
if [ -f /etc/mk.conf ] && ! grep -qxF "$MARK" /etc/mk.conf; then
	echo "FAILED: /etc/mk.conf exists and is not ours; move it away" >&2
	exit 1
fi
cat >/etc/mk.conf <<EOF
$MARK
WRKOBJDIR=/home/pobj
DISTDIR=/home/distfiles
PACKAGE_REPOSITORY=/home/packages
PORTS_PRIVSEP=No
MAKE_JOBS=$(sysctl -n hw.ncpuonline)
EOF

step "dependencies"
# shellcheck disable=SC2086
pkg_add -I $DEPS

for _p in $PORTS; do
	step "$_p"
	cd "/usr/ports/mystuff/$_p"
	make clean=all >/dev/null 2>&1
	make reinstall >"/home/build-$(echo "$_p" | tr / _).log" 2>&1 || {
		echo "FAILED $_p"
		exit 1
	}
done

step "checks"
for _p in $PORTS; do
	cd "/usr/ports/mystuff/$_p"
	make port-lib-depends-check 2>&1 | grep -v '^$' || true
done
Hyprland --version | head -1
ls "/home/packages/$(machine -a)/all"
step "DONE"
