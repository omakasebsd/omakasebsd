#!/bin/sh
#
# Build the OmakaseBSD install image from the OpenBSD install image.
# Runs as root on OpenBSD; build/image.sh runs it.
#
# usage: mkimage.sh outimage inimage dir
#
#   outimage  file of the wanted size to build the image in
#   inimage   the OpenBSD install image
#   dir       directory with the build input:
#              distrib/     patched OpenBSD source (only distrib/ is needed)
#              SHA256.sig   OpenBSD's signed checksums of the sets
#              firmware/    firmware packages to bundle and to unpack
#                           for the ramdisk kernel
#              firmware-system/
#                           firmware packages to bundle for the installed
#                           system only
#              packages/    packages to bundle, the list of those to
#                           install ("install") and the script that sets
#                           the new system up for them ("setup")
#              sizes        "ROOTMB=<megabytes of the first partition>"
#
# The image is laid out like OpenBSD's, plus a second filesystem:
#
#   i  EFI system partition with the boot loader
#   a  boot loader, ramdisk kernel, sets with their signed checksums, the
#      firmware packages, which the installer adds to the new system, and
#      the packages it installs there
#   b  the unpacked firmware of firmware/, base system's included, for the
#      installer to mount on /etc/firmware so that the ramdisk kernel can
#      load it
#

set -eu

[ $# -eq 3 ] || { echo "usage: mkimage.sh outimage inimage dir" >&2; exit 1; }
OUTIMG=$1
INIMG=$2
DIR=$(cd "$3" && pwd)

OSREV=$(sysctl -n kern.osrelease)
ARCH=$(machine)
TMP=$(mktemp -d /tmp/mkimage.XXXXXXXXXX)
SRCMNT=$TMP/src
DSTMNT=$TMP/dst
RDMNT=$TMP/rd

cleanup() {
	umount $RDMNT 2>/dev/null || true
	[ -z "${VND-}" ] || vnconfig -u "$VND" 2>/dev/null || true
	umount $DSTMNT 2>/dev/null || true
	umount $SRCMNT 2>/dev/null || true
	[ -z "${OUT-}" ] || vnconfig -u "$OUT" 2>/dev/null || true
	[ -z "${IN-}" ] || vnconfig -u "$IN" 2>/dev/null || true
	rm -rf "$TMP"
}
trap cleanup EXIT

# Work from a root-owned copy, so that the user who owns the staging tree
# cannot change what root reads, executes or extracts. Special files
# (symlinks, FIFOs, devices) in the input are rejected.
INPUT=$TMP/input
cp -R "$DIR" "$INPUT"
_bad=$(find "$INPUT" ! -type f ! -type d -print | head -n 1)
[ -z "$_bad" ] || { echo "mkimage: special file in $DIR: $_bad" >&2; exit 1; }
DIR=$INPUT
LISTDIR=$DIR/distrib/$ARCH/ramdisk_cd

ROOTMB=
while IFS= read -r _line; do
	case $_line in
	ROOTMB=*)
		[ -z "$ROOTMB" ] ||
			{ echo "mkimage: duplicate ROOTMB in $DIR/sizes" >&2; exit 1; }
		ROOTMB=${_line#ROOTMB=};;
	'') ;;
	*) echo "mkimage: bad line in $DIR/sizes: $_line" >&2; exit 1;;
	esac
done <"$DIR/sizes"
case $ROOTMB in
''|*[!0-9]*) echo "mkimage: bad ROOTMB in $DIR/sizes" >&2; exit 1;;
esac

mkdir $SRCMNT $DSTMNT $RDMNT

# The two images as disks, the way OpenBSD's own release build does it
# (distrib/amd64/iso). With the ramdisk further down that is three of the
# four vnd(4) devices of a stock kernel.
OUT=$(vnconfig "$OUTIMG")
IN=$(vnconfig "$INIMG")

# Partition the disk.
fdisk -yi -b 960 -f /usr/mdec/mbr $OUT >/dev/null
printf '/\t%dM\n/etc/firmware\t1M-*\t100%%\n' "$ROOTMB" |
	disklabel -wAT- $OUT >/dev/null
disklabel $OUT | sed -n '/^  [a-p]:/p'
disklabel $OUT | grep -q '^  b: .*4.2BSD' ||
	{ echo "mkimage: no partition b" >&2; exit 1; }

# The EFI system partition.
newfs -q -t msdos /dev/r${OUT}i
mount /dev/${OUT}i $DSTMNT
mkdir -p $DSTMNT/efi/boot
cp /usr/mdec/BOOTX64.EFI /usr/mdec/BOOTIA32.EFI $DSTMNT/efi/boot
umount $DSTMNT

# The ramdisk kernel: unpack the ramdisk, install the scripts the way
# distrib/miniroot/list2sh.awk does, apply the list's chmod commands, and put
# the ramdisk back.
mount -o ro /dev/${IN}a $SRCMNT
gzip -dc $SRCMNT/bsd >"$TMP/bsd.rd"
rdsetroot -x "$TMP/bsd.rd" "$TMP/mr.fs"
VND=$(vnconfig "$TMP/mr.fs")
mount /dev/${VND}a $RDMNT
sed -n 's/^SCRIPT[[:space:]]*${CURDIR}\/\([^[:space:]]*\)[[:space:]]*\([^[:space:]]*\)$/\1 \2/p' \
    "$LISTDIR/list" |
while read -r _src _dst; do
	case $_dst in
	''|/*|..|../*|*/..|*/../*)
		echo "mkimage: unsafe ramdisk path: $_dst" >&2; exit 1;;
	esac
	_srcfile=$(realpath "$LISTDIR/$_src") || exit 1
	case $_srcfile in
	"$DIR"/distrib/*) ;;
	*) echo "mkimage: ramdisk source outside distrib: $_src" >&2; exit 1;;
	esac
	[ -f "$_srcfile" ] ||
		{ echo "mkimage: not a file: $_src" >&2; exit 1; }
	echo "ramdisk: $_dst"
	sed -e '/^[ 	]*#[ 	].*$/d' -e '/^[ 	]*#$/d' \
	    <"$_srcfile" >"$RDMNT/$_dst"
done
sed -n 's/^SPECIAL[[:space:]]*chmod[[:space:]][[:space:]]*\([0-7][0-7][0-7][0-7]*\)[[:space:]][[:space:]]*\([^[:space:]]*\)$/\1 \2/p' \
    "$LISTDIR/list" |
while read -r _mode _path; do
	case $_path in
	''|/*|..|../*|*/..|*/../*)
		echo "mkimage: unsafe chmod path: $_path" >&2; exit 1;;
	esac
	chmod "$_mode" "$RDMNT/$_path"
done
cp "$DIR/bsd.fido" "$TMP/bsd.rd"
(cd "$DIR/yubikey" && sha256 keytest BOOTX64.EFI OPENBSD.EFI) >"$RDMNT/etc/yubikey.sha256"
(cd "$RDMNT/dev" && sh /dev/MAKEDEV fido && chmod 600 fido/*)
df -k $RDMNT | sed 1d
umount $RDMNT
vnconfig -u "$VND"
VND=
rdsetroot "$TMP/bsd.rd" "$TMP/mr.fs"
gzip -9cn "$TMP/bsd.rd" >"$TMP/bsd.gz"

# The install filesystem.
newfs -q -O 1 -m 0 -o space -i 524288 /dev/r${OUT}a
mount /dev/${OUT}a $DSTMNT
objcopy -S -R .comment /usr/mdec/boot $DSTMNT/boot
installboot -r $DSTMNT $OUT /usr/mdec/biosboot $DSTMNT/boot
install -c -m 555 -o root -g wheel "$TMP/bsd.gz" $DSTMNT/bsd
ln $DSTMNT/bsd $DSTMNT/bsd.rd
mkdir -p $DSTMNT/$OSREV/$ARCH
cp -p $SRCMNT/$OSREV/$ARCH/* $DSTMNT/$OSREV/$ARCH
install -c -m 644 -o root -g wheel "$DIR/SHA256.sig" $DSTMNT/$OSREV/$ARCH
install -c -m 644 -o root -g wheel "$DIR"/firmware/*.tgz \
    "$DIR"/firmware-system/*.tgz $DSTMNT
mkdir "$DSTMNT/yubikey"
install -c -m 555 -o root -g wheel "$DIR"/yubikey/* "$DSTMNT/yubikey"
mkdir $DSTMNT/packages
install -c -m 644 -o root -g wheel "$DIR"/packages/* $DSTMNT/packages
df -k $DSTMNT | sed 1d
umount $DSTMNT

# The base system's firmware, from the base set: /etc/firmware of the
# machine this runs on also holds what fw_update(8) has installed there.
# MKIMAGE_BASEFW names a directory to take it from instead.
BASEFW=${MKIMAGE_BASEFW:-$TMP/base/etc/firmware}
if [ -z "${MKIMAGE_BASEFW-}" ]; then
	mkdir "$TMP/base"
	tar -xzf $SRCMNT/$OSREV/$ARCH/base$(echo $OSREV | tr -d .).tgz \
	    -C "$TMP/base" ./etc/firmware
fi
ls "$BASEFW"/* >/dev/null 2>&1 ||
	{ echo "mkimage: no firmware in $BASEFW" >&2; exit 1; }
umount $SRCMNT

# The firmware filesystem.
newfs -q -O 1 -m 0 -o space /dev/r${OUT}b
mount /dev/${OUT}b $DSTMNT
cp -p "$BASEFW"/* $DSTMNT
for _f in "$DIR"/firmware/*.tgz; do
	mkdir "$TMP/fw"
	tar -xzf "$_f" -C "$TMP/fw" firmware
	cp -Rp "$TMP"/fw/firmware/* $DSTMNT
	rm -rf "$TMP/fw"
done
chown -R root:wheel $DSTMNT
df -k $DSTMNT | sed 1d
umount $DSTMNT

vnconfig -u "$IN"
IN=
vnconfig -u "$OUT"
OUT=

echo "mkimage: done"
