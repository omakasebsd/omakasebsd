#!/bin/sh
#
# Build the OmakaseBSD install image, work/out/omakasebsd<rev>.img.
#
# usage: image.sh
#
# Makes a new image from the pinned OpenBSD install image, the patched
# installer in work/src, the bundled firmware packages and the bundled
# packages. Runs on an OmakaseBSD machine and needs the patched source
# (scripts/src.sh init) and the packages (build/packages.sh).
#
# The image is put together by build/mkimage.sh, which has to mount
# filesystems and therefore runs as root, through doas(1).

ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/scripts/lib.sh"

OUT=$WORK/out/omakasebsd$OSREV.img
UPSTREAM=$OPENBSD_ARCH/install$OSREV.img
STAGE=$WORK/out/stage
PKGS=$WORK/packages/$OPENBSD_ARCH

need_native
[ -d "$SRC/.git" ] || die "$SRC not found; run scripts/src.sh init"
[ -z "$(git -C "$SRC" status --porcelain)" ] ||
	echo "warning: building with uncommitted changes in $SRC" >&2
ls "$PKGS"/ours/*.tgz "$PKGS"/deps/*.tgz >/dev/null 2>&1 ||
	die "no packages in $PKGS; see build/packages.sh"

# shellcheck disable=SC2046
"$ROOT/scripts/fetch.sh" "$UPSTREAM" $(firmware_files)

# A package of ours must not also be among the dependencies: both are
# copied into one directory, where one would silently replace the other.
for _f in "$PKGS"/ours/*.tgz; do
	[ ! -e "$PKGS/deps/${_f##*/}" ] ||
		die "${_f##*/} is in both ours/ and deps/ of $PKGS"
done

rm -rf "$STAGE"
mkdir -p "$STAGE/firmware" "$STAGE/firmware-system" "$STAGE/packages"
cp "$PKGS"/ours/*.tgz "$PKGS"/deps/*.tgz "$STAGE/packages"
case ${OMAKASE_YUBIKEY:-0} in
0) ;;
1)
	grep -q '^install_key_boot()' "$SRC/distrib/miniroot/install.sub" ||
		die 'YubiKey installer patch missing; refresh work/src'
	sh "$ROOT/build/yubikey.sh"
	cp "$WORK/yubikey/bsd" "$STAGE/bsd.fido"
	cp -R "$WORK/yubikey/files" "$STAGE/yubikey"
	OUT=$WORK/out/omakasebsd$OSREV-yubikey.img
	;;
*) die 'OMAKASE_YUBIKEY must be 0 or 1' ;;
esac

# Every package the installer is told to install must be on the image, or
# the install fails at its end, offline. Names as in build/packages.sh.
_missing=
# shellcheck disable=SC2086
for _s in $(printf '%s\n' $BUNDLED_PACKAGES_DESKTOP $BUNDLED_PACKAGES_SERVER |
    sort -u); do
	ls "$STAGE/packages" | grep -q "^$_s-[0-9][^-]*\.tgz\$" ||
		_missing="$_missing $_s"
done
[ -z "$_missing" ] ||
	die "not in $PKGS:$_missing; run build/packages.sh"

# Size the image: the first filesystem holds what the OpenBSD image holds
# plus the firmware packages and the bundled packages, the second the
# unpacked firmware (about 11M of it from the base system). The packages
# are measured as staged, so each counts once. Sizes in megabytes, with
# room to spare.
size_mb() {
	echo $(( ($(cat "$@" | wc -c) + 1048575) / 1048576 ))
}
# shellcheck disable=SC2086
_fw=$(firmware_files $BUNDLED_FIRMWARE | sed "s,^,$DL/,")
# shellcheck disable=SC2086
_fwsys=$(firmware_files $BUNDLED_FIRMWARE_SYSTEM | sed "s,^,$DL/,")
# shellcheck disable=SC2086
ROOTMB=$(( $(size_mb "$DL/$UPSTREAM") + $(size_mb $_fw $_fwsys) +
    $(size_mb "$STAGE"/packages/*.tgz) + 16 ))
if [ -d "$STAGE/yubikey" ]; then
	ROOTMB=$((ROOTMB + $(size_mb "$STAGE"/yubikey/*) + 2))
fi
# Only the firmware the ramdisk kernel may load is unpacked.
# shellcheck disable=SC2086
FWMB=$(( ($(for _f in $_fw; do gzip -dc "$_f"; done | wc -c) / 1048576 + 11) * 12 / 10 + 8 ))

echo "$BUNDLED_PACKAGES_DESKTOP" >"$STAGE/packages/install-desktop"
echo "$BUNDLED_PACKAGES_SERVER" >"$STAGE/packages/install-server"
cp "$ROOT/build/pkg-setup.sh" "$STAGE/packages/setup"
cp "$ROOT/site/usr/local/bin/devvm" "$ROOT/site/usr/local/libexec/devvm-build" \
    "$ROOT/site/usr/local/libexec/devvm-pf" \
    "$ROOT/site/usr/local/libexec/devvm-ubuntu" "$STAGE/packages"
cp "$ROOT/signify/omakasebsd-$OSREV-pkg.pub" "$STAGE/packages"
# shellcheck disable=SC2086
cp $_fw "$STAGE/firmware"
# shellcheck disable=SC2086
cp $_fwsys "$STAGE/firmware-system"
cp "$PINNED/$OPENBSD_ARCH/SHA256.sig" "$STAGE"
ln -s "$SRC/distrib" "$STAGE/distrib"
echo "ROOTMB=$ROOTMB" >"$STAGE/sizes"

rm -f "$OUT.tmp"
dd if=/dev/zero of="$OUT.tmp" bs=1048576 count=0 \
    seek=$((ROOTMB + FWMB + 1)) 2>/dev/null

as_root sh "$ROOT/build/mkimage.sh" "$OUT.tmp" "$DL/$UPSTREAM" "$STAGE"

rm -rf "$STAGE"
mv "$OUT.tmp" "$OUT"
echo "built $OUT ($((ROOTMB + FWMB + 1))M)"
