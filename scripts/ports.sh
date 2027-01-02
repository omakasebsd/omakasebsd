#!/bin/sh
#
# Build the ports in ports/ on this machine, with the OpenBSD ports
# framework.
#
# usage: ports.sh build [port ...] | make port [make-argument ...] | tree
#
#   build  Build, package and install the named ports, e.g.
#          "wayland/hyprland"; without names, all of them in dependency
#          order. The package files are copied to work/packages/<arch>/ours/,
#          where build/packages.sh and scripts/pkg-publish.sh look for them.
#          After building single ports, remove older versions of their
#          packages from there by hand.
#          Logs go to work/ports-log/.
#   make   Run make(1) in the directory of a port with the settings below,
#          e.g. "ports.sh make wayland/hyprland update-plist".
#   tree   Only fetch and unpack the ports tree.
#
# Runs on an OmakaseBSD machine, as a normal user; doas(1) is used to
# install packages. Nothing outside the checkout is configured:
#
# - The ports tree of the release is unpacked under work/ports/, and the
#   build directories, distfiles and packages of the framework live there
#   too. /usr/ports is not used, and the directories are given on make's
#   command line, so that an /etc/mk.conf which names others does not
#   redirect the build.
# - Our ports are built where they are, in ports/: PORTSDIR_PATH puts that
#   directory in front of the tree.
# - Build dependencies that OpenBSD has packages for are installed as
#   packages, so only our own ports are compiled. Each port is installed
#   once it is built, because the later ones need the earlier ones; an
#   installed package of the same version is replaced.

ROOT=$(cd "$(dirname "$0")/.." && pwd -P)
. "$ROOT/scripts/lib.sh"

PORTSDIR=$(mkdir -p "$WORK" && cd "$WORK" && pwd -P)/ports
# Where our ports are. The Try build (try/README.md) also has those in
# try/ports/, which only its image needs and which are found first; the
# others do not see them, so that a port there cannot replace OpenBSD's
# for them, even as a dependency.
OURPORTS=$ROOT/ports
_where=ports/
if try_build; then
	OURPORTS=$ROOT/try/ports:$OURPORTS
	_where="try/ports/ or ports/"
fi
OURS=$WORK/packages/$OPENBSD_ARCH/ours
LOGS=$WORK/ports-log

# In dependency order.
PORTS="devel/glaze wayland/hyprwayland-scanner wayland/hyprutils
    wayland/hyprlang wayland/hyprland-protocols wayland/hyprcursor
    wayland/hyprgraphics wayland/hyprwire wayland/aquamarine
    wayland/hyprtoolkit wayland/hyprland-guiutils wayland/hyprland
    wayland/hyprpicker wayland/hyprsunset
    net/localsend-cli net/localsend-gui
    sysutils/omakase-update
    wayland/quickshell wayland/omarchy devel/crush www/omakasebsd-firefox
    net/zakura net/zebrad net/zingod net/zinder net/ztreamer
    devel/hermes-agent devel/hermes-firewall www/forgejo devel/biome
    net/flare-messenger
    security/yubico/yubikey-manager
    security/routstr-confidential-provers net/routstrd"
if [ "$OPENBSD_ARCH" = amd64 ]; then
	PORTS="$PORTS net/signal-cli sysutils/herdr"
fi

# Packages the ports above need to build or to run. What is missing here is
# built from the ports tree instead, which works but takes longer. unzip--
# is unzip without a flavor, the one the framework uses for .zip distfiles
# (devel/crush); plain "unzip" is ambiguous with the iconv flavor.
DEPS="cmake ninja abseil-cpp cairo e2fsprogs epoll-shim giflib
    git glslang go hwdata iniparser jpeg lcms2 libcanberra libdisplay-info libei
    libffi libheif libinotify libinput-openbsd libjxl libmagic librsvg
    libudev-openbsd libwebp libxkbcommon libzip lua%5.5 muparser pango png
    pugixml re2 readline seatd spirv-tools tomlplusplus udis86 unzip-- wayland
    wayland-protocols xcb-util-errors xwayland cli11 glib2 pipewire polkit
    qt6-qtbase qt6-qtdeclarative qt6-qtshadertools qt6-qtsvg qt6-qttools
    qt6-qtwayland vulkan-headers xdg-utils firefox rust cargo-generate-vendor
    protobuf zstd esbuild node
    py3-Pillow py3-aiohttp py3-certifi py3-croniter py3-cryptography
    py3-defusedxml py3-dotenv py3-fastapi py3-httptools py3-httpx py3-jinja2
    py3-jsonschema py3-jwt py3-markdown py3-mutagen py3-openai py3-packaging
    py3-pathspec py3-prompt_toolkit py3-psutil py3-ptyprocess py3-pydantic
    py3-python-multipart py3-qrcode py3-requests py3-rich py3-ruamel.yaml
    py3-ruamel.yaml.clib py3-setproctitle py3-snowballstemmer py3-socks
    py3-starlette py3-tiktoken py3-tomli_w py3-truststore py3-urllib3
    py3-uvicorn py3-uvloop py3-wcwidth py3-websockets ripgrep"

step() {
	echo "=== $(date +%H:%M:%S) $*"
}

# Fetch, verify and unpack the ports tree of the release.
tree() {
	[ -f "$PORTSDIR/Makefile" ] && return
	step "ports tree"
	"$ROOT/scripts/fetch.sh" ports.tar.gz
	rm -rf "$PORTSDIR.tmp"
	mkdir -p "$PORTSDIR.tmp"
	tar -xzf "$DL/ports.tar.gz" -C "$PORTSDIR.tmp"
	mv "$PORTSDIR.tmp/ports" "$PORTSDIR"
	rmdir "$PORTSDIR.tmp"
}

# Add the users and groups of our ports (ports/user.list) to the tree's
# list, which pkg_create(1) checks them against. An ID that the tree
# already gives to someone else is an error.
users() {
	_list=$PORTSDIR/infrastructure/db/user.list
	while read -r _id _rest; do
		case $_id in ''|'#'*) continue;; esac
		_have=$(grep "^$_id[[:space:]]" "$_list" || true)
		if [ -z "$_have" ]; then
			printf '%s %s\n' "$_id" "$_rest" >>"$_list"
		elif [ "$(echo $_have)" != "$(echo $_id $_rest)" ]; then
			die "ID $_id of ports/user.list is taken in the ports tree: $_have"
		fi
	done <"$ROOT/ports/user.list"
}

# Print the directory of port $1, e.g. wayland/hyprland, or fail.
port_dir() {
	_IFS=$IFS
	IFS=:
	for _d in $OURPORTS; do
		[ -f "$_d/$1/Makefile" ] || continue
		IFS=$_IFS
		echo "$_d/$1"
		return
	done
	IFS=$_IFS
	die "no port $1 in $_where"
}

# Run make in the directory of port $1 with the remaining arguments.
port_make() {
	_dir=$(port_dir "$1")
	shift
	_sudo=
	if [ "$(id -u)" -ne 0 ]; then
		# The framework marks its own package directory as trusted
		# for pkg_add(1) through the environment, which doas(1)
		# resets. Hand the variable through.
		_sudo=$WORK/ports-doas
		printf '%s\n' '#!/bin/sh' \
		    'exec doas env TRUSTED_PKG_PATH="$TRUSTED_PKG_PATH" "$@"' \
		    >"$_sudo"
		chmod 755 "$_sudo"
	fi
	(cd "$_dir" &&
	    make PORTSDIR="$PORTSDIR" PORTSDIR_PATH="$OURPORTS:$PORTSDIR" \
	    WRKOBJDIR="$PORTSDIR/pobj" DISTDIR="$PORTSDIR/distfiles" \
	    PACKAGE_REPOSITORY="$PORTSDIR/packages" \
	    PLIST_REPOSITORY="$PORTSDIR/plist" \
	    BULK_COOKIES_DIR="$PORTSDIR/bulk/$(machine -a)" \
	    UPDATE_COOKIES_DIR="$PORTSDIR/update/$(machine -a)" \
	    PORTS_PRIVSEP=No SUDO="$_sudo" "$@")
}

build() {
	_all=false
	# shellcheck disable=SC2086
	[ $# -gt 0 ] || { _all=true; set -- $PORTS; }
	for _p; do
		port_dir "$_p" >/dev/null
	done
	tree
	users

	step "dependencies"
	for _p; do
		if [ "$_p" = sysutils/herdr ]; then
			DEPS="$DEPS zig"
		elif [ "$_p" = net/zebrad ]; then
			DEPS="$DEPS libgit2 llvm%22"
		elif [ "$_p" = net/zinder ]; then
			DEPS="$DEPS bzip2 llvm%22"
		elif [ "$_p" = net/flare-messenger ]; then
			DEPS="$DEPS meson gettext-tools blueprint-compiler libsecret
			    libspelling libadwaita gtk+4 gtksourceview5 dconf sqlcipher
			    sqlite3 desktop-file-utils gtk4-update-icon-cache"
		elif [ "$_p" = net/signal-cli ]; then
			DEPS="$DEPS jdk%25 sqlite-jdbc llvm%22 zip"
		elif [ "$_p" = security/yubico/yubikey-manager ]; then
			DEPS="$DEPS py3-build py3-installer py3-poetry-core py3-click
			    py3-fido2 py3-keyring py3-python-pskc py3-pyscard pcsc-lite ccid"
		fi
	done
	if try_build; then
		# The Try build (try/README.md) installs only those not
		# installed yet: pkg_add(1) fails on one that a port of ours
		# replaces (wayland/libinput-openbsd).
		_deps=
		for _d in $DEPS; do
			case $_d in
			*%*|*--) _deps="$_deps $_d" ;;
			*) pkg_info -qe "$_d-*" || _deps="$_deps $_d" ;;
			esac
		done
		# shellcheck disable=SC2086
		[ -z "$_deps" ] || as_root pkg_add -I $_deps
	else
		# shellcheck disable=SC2086
		as_root pkg_add -I $DEPS
	fi

	# The Try build also lets pkg_add(1) take run dependencies that are
	# not installed yet from the mirror: with TRUSTED_PKG_PATH set, it
	# no longer looks there by itself. Empty, the word disappears from
	# the command below.
	_pkg_path=
	if try_build; then
		_pkg_path=PKG_PATH=installpath
	fi

	mkdir -p "$LOGS" "$OURS"
	for _p; do
		step "$_p"
		_log=$LOGS/$(echo "$_p" | tr / _).log
		# Not "make reinstall": it first deletes the installed
		# package, which pkg_delete(1) refuses when other packages
		# need it, and then finds nothing left to do. Build the
		# package, then have pkg_add(1) replace the installed one.
		port_make "$_p" clean='work packages' >/dev/null 2>&1 </dev/null ||
			true
		port_make "$_p" package >"$_log" 2>&1 </dev/null ||
			die "$_p failed, see $_log"
		# shellcheck disable=SC2046,SC2086
		as_root env TRUSTED_PKG_PATH="$PORTSDIR/packages/$(machine -a)/all/" \
		    $_pkg_path pkg_add -I -r -D installed \
		    $(port_make "$_p" show=PKGFILES) >>"$_log" 2>&1 ||
			die "$_p could not be installed, see $_log"
	done

	step "checks"
	for _p; do
		port_make "$_p" port-lib-depends-check 2>&1 | grep -v '^$' || true
	done

	# A build of everything replaces the collected packages, so that no
	# older version of one stays behind next to the new one.
	step "packages"
	$_all && rm -f "$OURS"/*.tgz
	for _p; do
		for _f in $(port_make "$_p" show=PKGFILES); do
			[ -f "$_f" ] || die "$_p: no package file $_f"
			cp "$_f" "$OURS/"
			echo "$OURS/${_f##*/}"
		done
	done
	step "DONE"
}

need_native
# Compilers need more memory than the default data size limit of a login
# class allows; the Go compiler gives up at 1.5G.
ulimit -d "$(ulimit -Hd)"
case ${1-} in
build)	shift; build "$@";;
make)	shift
	[ $# -gt 0 ] || die "usage: ports.sh make port [make-argument ...]"
	tree
	users
	port_make "$@";;
tree)	tree;;
*)	die "usage: ports.sh build [port ...] | make port [make-argument ...] | tree";;
esac
