#!/bin/sh
#
# Build the Try OmakaseBSD factory image, work/out/try/omakasebsd-try<rev>.img,
# the disk that the Try OmakaseBSD app for Apple Silicon Macs starts its VM
# from. See try/README.md.
#
# usage: try-image.sh
#
# Runs in an OpenBSD/arm64 VM of the release in upstream.conf, as a normal
# user who may use doas(1); the architecture is arm64 whatever OMAKASE_ARCH
# says. Needs our arm64 packages and their dependencies (OMAKASE_ARCH=arm64
# scripts/ports.sh build ... and build/packages.sh, see try/README.md).
#
# The image holds OpenBSD's sets, unchanged, the Try kernel (OpenBSD's
# GENERIC.MP with the patches in try/patches/), and the desktop packages of
# an OmakaseBSD install, set up the way the installer sets up a desktop.
#
# TRY_DISK_GIB sets the size of the disk, 16 by default. The VM grows the
# root filesystem to a larger disk when it boots.

OMAKASE_ARCH=arm64
export OMAKASE_ARCH
ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/scripts/lib.sh"

T=$WORK/try
OUTDIR=$WORK/out/try
OUT=$OUTDIR/omakasebsd-try$OSREV.img
STAGE=$OUTDIR/stage
PKGS=$WORK/packages/$OPENBSD_ARCH
SETS="base comp man xbase xfont xserv xshare"
DISK_GIB=${TRY_DISK_GIB:-16}

need_native
ls "$PKGS"/ours/*.tgz "$PKGS"/deps/*.tgz >/dev/null 2>&1 ||
	die "no packages in $PKGS; see try/README.md"
ls "$PKGS"/ours/libinput-openbsd-*.tgz >/dev/null 2>&1 ||
	die "no libinput-openbsd in $PKGS/ours: build wayland/libinput-openbsd (try/ports)"

_files="sys.tar.gz src.tar.gz $OPENBSD_ARCH/bsd.rd"
for _s in $SETS; do
	_files="$_files $OPENBSD_ARCH/$_s$OSREV.tgz"
done
# shellcheck disable=SC2086
"$ROOT/scripts/fetch.sh" $_files

# The Try kernel: OpenBSD's sys/ with try/patches/, built again when the
# patches change. Its compile directory is named GENERIC.MP, as
# OpenBSD's: the name is the kernel's kern.osversion, by which
# syspatch(8) chooses the objects of a kernel erratum and
# reorder_kernel(8) finds the objects to link (see try/README.md).
K=$T/GENERIC.MP
_stamp=$(cat "$PINNED/SHA256.sig" "$ROOT"/try/patches/*.patch |
    sha256_of /dev/stdin)
if [ ! -f "$K/bsd" ] || [ "$(cat "$T/kernel.stamp" 2>/dev/null)" != "$_stamp" ]; then
	echo "=== Try kernel"
	rm -rf "$T/sys" "$T/kernel" "$K" "$T/kernel.stamp"
	mkdir -p "$T"
	tar -xzf "$DL/sys.tar.gz" -C "$T"
	for _p in "$ROOT"/try/patches/*.patch; do
		echo "${_p##*/}"
		patch -s -p1 -d "$T" <"$_p" || die "${_p##*/} does not apply"
	done
	config -b "$K" -s "$T/sys" "$T/sys/arch/arm64/conf/GENERIC.MP"
	(cd "$K" && make -s -j"$(sysctl -n hw.ncpuonline)") >"$T/kernel.log" 2>&1 ||
		die "the kernel did not build, see $T/kernel.log"
	echo "$_stamp" >"$T/kernel.stamp"
fi

# The growfs(8) with which the VM grows its root (try/mount_growfs):
# OpenBSD's sbin/growfs with try/growfs-patches/, which fix how it moves
# the blocks in the way of a larger cylinder group summary (see
# try/upstream-bugs.md). /sbin/growfs stays OpenBSD's.
echo "=== Try growfs"
rm -rf "$T/growfs"
mkdir -p "$T/growfs"
tar -xzf "$DL/src.tar.gz" -C "$T/growfs" sbin/growfs
for _p in "$ROOT"/try/growfs-patches/*.patch; do
	echo "${_p##*/}"
	patch -s -p1 -d "$T/growfs" <"$_p" || die "${_p##*/} does not apply"
done
(cd "$T/growfs/sbin/growfs" && make -s) >"$T/growfs.log" 2>&1 ||
	die "growfs did not build, see $T/growfs.log"

# Every package the installer installs on a desktop must be there.
_missing=
for _s in $BUNDLED_PACKAGES_DESKTOP; do
	ls "$PKGS"/ours "$PKGS"/deps | grep -q "^$_s-[0-9][^-]*\.tgz\$" ||
		_missing="$_missing $_s"
done
[ -z "$_missing" ] || die "not in $PKGS:$_missing; run build/packages.sh"

# Packages that the desktop installs the first time a feature is used
# (omarchy-require-pkg), from ours. The image carries them, not
# installed, in a package directory of its own, so that first use works
# without our package repository, which has no arm64 packages yet, and
# offline. What they depend on must be installed already.
TRY_FIRST_USE="hyprpicker hyprsunset localsend-cli localsend-gui"
_first=
for _s in $TRY_FIRST_USE; do
	_f=$(ls "$PKGS"/ours | grep "^$_s-[0-9][^-]*\.tgz\$") ||
		die "no $_s in $PKGS/ours (first-use package)"
	_first="$_first $_f"
	_plist=$(pkg_info -D unsigned -f "$PKGS/ours/$_f") ||
		die "cannot read the packing list of $_f"
	for _d in $(echo "$_plist" | sed -n 's/^@depend [^:]*:\([^:]*\)-\*:.*/\1/p'); do
		echo " $TRY_FIRST_USE " | grep -q " $_d " &&
			die "$_s depends on $_d, another first-use package"
		ls "$PKGS"/ours "$PKGS"/deps | grep -q "^$_d-[0-9][^-]*\.tgz\$" ||
			die "$_s depends on $_d, which the image does not have"
	done
done

rm -rf "$STAGE"
mkdir -p "$STAGE/sets" "$STAGE/packages"
for _s in $SETS; do
	ln "$DL/$OPENBSD_ARCH/$_s$OSREV.tgz" "$STAGE/sets/" 2>/dev/null ||
		cp "$DL/$OPENBSD_ARCH/$_s$OSREV.tgz" "$STAGE/sets/"
done
cp "$K/bsd" "$STAGE/bsd"
# Its objects, as the kernel's Makefile puts them in
# /usr/share/relink/kernel/GENERIC.MP ("make install").
(cd "$K" && tar -cf - Makefile makegap.sh ld.script *.o) >"$STAGE/relink-kernel.tar" ||
	die "cannot pack the Try kernel's objects"
cp "$DL/$OPENBSD_ARCH/bsd.rd" "$STAGE/bsd.rd"
# Ours in place of OpenBSD's of the same name: build/packages.sh fetches
# OpenBSD's libinput-openbsd, which the Hyprland ports depend on, and
# ours has to be the one installed.
cp "$PKGS"/deps/*.tgz "$STAGE/packages"
for _f in "$PKGS"/ours/*.tgz; do
	_stem=$(basename "$_f" .tgz | sed 's/-[0-9][^-]*$//')
	rm -f "$STAGE/packages/$_stem"-[0-9]*.tgz
	cp "$_f" "$STAGE/packages"
done
echo "$BUNDLED_PACKAGES_DESKTOP libinput-openbsd" >"$STAGE/packages/install"
cp "$ROOT/build/pkg-setup.sh" "$STAGE/packages/setup"
cp "$ROOT/signify/omakasebsd-$OSREV-pkg.pub" "$STAGE/packages"
cp "$ROOT/try/setup.sh" "$STAGE/packages/try-setup"
cp "$ROOT/try/mount_growfs" "$STAGE/packages/mount_growfs"
cp "$T/growfs/sbin/growfs/growfs" "$STAGE/packages/try-growfs"
# What makes the desktop follow the app's window (try/README.md).
cc -O2 -Wall -I/usr/X11R6/include -I/usr/X11R6/include/libdrm \
    -o "$STAGE/packages/try-displaywatch" "$ROOT/try/displaywatch.c" \
    -L/usr/X11R6/lib -ldrm || die "try/displaywatch.c did not build"
cp "$ROOT/try/follow-display" "$STAGE/packages/try-follow-display"
cp "$ROOT/try/try_display" "$STAGE/packages/try_display"
cp "$ROOT/try/display-on.lua" "$STAGE/packages/try-display-on.lua"
cp "$ROOT/try/display-size.lua" "$STAGE/packages/try-display-size.lua"
cp "$ROOT/try/kernel-check" "$STAGE/packages/try-kernel-check"
# The clipboard shared with the Mac, and the user from the app's first-run
# form (try/README.md).
cc -O2 -Wall -o "$STAGE/packages/try-clipboard" "$ROOT/try/clipboard.c" ||
	die "try/clipboard.c did not build"
cp "$ROOT/try/clipboard-start" "$STAGE/packages/try-clipboard-start"
cp "$ROOT/try/clipboard.lua" "$STAGE/packages/try-clipboard.lua"
cp "$ROOT/try/firstboot" "$STAGE/packages/try-firstboot"
# The first-use packages, signed, since pkg_add(1) takes no unsigned
# package without -D unsigned: with a key made for this image alone (see
# try/README.md, "First use"). Its secret key, which has no passphrase,
# lives in a private directory outside work/ only while pkg_sign runs and
# is overwritten and removed right after; the public key goes into the
# image's /etc/signify (try/setup.sh).
_key=omakasebsd-try-$OSREV-pkg
_kd=$(mktemp -d /tmp/try-firstuse.XXXXXXXXXX) || die "mktemp failed"
chmod 700 "$_kd"
mkdir "$_kd/src" "$STAGE/packages/firstuse"
for _f in $_first; do
	ln -s "$PKGS/ours/$_f" "$_kd/src/$_f"
done
_status=1
if signify -G -n -p "$STAGE/packages/$_key.pub" -s "$_kd/$_key.sec"; then
	pkg_sign -s signify2 -s "$_kd/$_key.sec" -o "$STAGE/packages/firstuse" \
	    -S "$_kd/src" $_first >"$_kd/sign.log" 2>&1
	_status=$?
	[ $_status = 0 ] || cat "$_kd/sign.log" >&2
fi
rm -P -f "$_kd/$_key.sec"
rm -rf "$_kd"
[ $_status = 0 ] || die "cannot sign the first-use packages"

mkdir -p "$OUTDIR"
rm -f "$OUT.tmp"
dd if=/dev/null of="$OUT.tmp" bs=1m count=0 seek=$((DISK_GIB * 1024)) 2>/dev/null
as_root sh "$ROOT/build/mktryimage.sh" "$OUT.tmp" "$STAGE"
rm -rf "$STAGE"
mv "$OUT.tmp" "$OUT"
echo "built $OUT (${DISK_GIB}G)"

# The compressed image the app takes (FACTORY_IMAGE=...img.zst).
if command -v zstd >/dev/null; then
	zstd -q -f -T0 -10 "$OUT" -o "$OUT.zst"
	echo "built $OUT.zst ($(($(stat -f %z "$OUT.zst") / 1048576))M)"
fi
