#!/bin/sh
#
# Build the Try OmakaseBSD disk in an image file. Runs as root on
# OpenBSD/arm64; build/try-image.sh runs it.
#
# usage: mktryimage.sh image dir
#
#   image  file of the wanted size, empty
#   dir    directory with the build input:
#           sets/      OpenBSD's sets
#           bsd        the Try kernel
#           relink-kernel.tar  its objects, Makefile and link script
#           bsd.rd     OpenBSD's ramdisk kernel
#           packages/  the packages to install, the list of them
#                      ("install"), build/pkg-setup.sh as "setup", our
#                      package key, try/setup.sh as "try-setup",
#                      try/mount_growfs, and try-displaywatch (built
#                      from try/displaywatch.c), try-follow-display,
#                      try_display, try-display-on.lua,
#                      try-display-size.lua, try-kernel-check,
#                      try-growfs, the first-use packages
#                      (firstuse/) and the public key they are signed
#                      with, which try/setup.sh installs
#
# The disk: a GPT with an EFI system partition holding OpenBSD's boot
# loader as \EFI\BOOT\BOOTAA64.EFI, and an OpenBSD partition with a
# swap partition, b, at its start and one filesystem, /, after it, which
# the VM grows to the end of a larger disk when it boots
# (try/mount_growfs). The swap is not optional: without any, the kernel
# kills a process with SIGKILL when a page fault finds no free page at
# once, even with gigabytes free, instead of waiting for one; the VM then
# loses daemons such as dhcpleased(8) while it boots.
#
# What the installer does on a desktop install is done here in a chroot:
# the sets, the device nodes, the user, the bundled packages and the
# installer's packages/setup. Then try/setup.sh adds what only the VM
# needs. Nothing that has to differ between machines is made here: ssh
# host keys, random seeds and other keys are made when the VM first boots.

set -eu

[ $# -eq 2 ] || { echo "usage: mktryimage.sh image dir" >&2; exit 1; }
IMG=$1
DIR=$(cd "$2" && pwd)

USER=omakase
PASSWORD=omakase
# The EFI system partition, in sectors; the size OpenBSD's installer
# gives it. try/mount_growfs relies on it.
ESP=532480
SWAP=2G
TMP=$(mktemp -d /tmp/mktryimage.XXXXXXXXXX)
MNT=$TMP/root
PKGMNT=$MNT/mnt

cleanup() {
	umount "$PKGMNT" 2>/dev/null || true
	[ -z "${PVND-}" ] || vnconfig -u "$PVND" 2>/dev/null || true
	umount "$MNT" 2>/dev/null || true
	[ -z "${VND-}" ] || vnconfig -u "$VND" 2>/dev/null || true
	rm -rf "$TMP"
}
trap cleanup EXIT

# Work from a root-owned copy, so that the user who owns the staging tree
# cannot change what root reads, executes or extracts. Special files
# (symlinks, FIFOs, devices) in the input are rejected.
INPUT=$TMP/input
cp -R "$DIR" "$INPUT"
_bad=$(find "$INPUT" ! -type f ! -type d -print | head -n 1)
[ -z "$_bad" ] || { echo "mktryimage: special file in $DIR: $_bad" >&2; exit 1; }
DIR=$INPUT

mkdir "$MNT"

VND=$(vnconfig "$IMG")
fdisk -gy -b $ESP "$VND" >/dev/null
# The automatic layout names the partitions in the order they are on the
# disk, so / goes in first and is then moved behind the swap.
printf '/\t1G-*\t100%%\n' | disklabel -wAT- "$VND"
printf 'd a\na b\n\n%s\nswap\na a\n\n*\n\nw\nq\n' "$SWAP" |
    disklabel -E "$VND" >/dev/null
DUID=$(disklabel "$VND" | sed -n 's/^duid: //p')
disklabel "$VND" | sed -n '/^  [a-p]:/p'
installboot -p "$VND"

newfs -q "/dev/r${VND}a"
mount "/dev/${VND}a" "$MNT"
# Room for the cylinder group summary to grow into, kept for good. When
# / grows past a multiple of 128 cylinder groups, the summary right after
# the inodes of group 0 needs more fragments, and growfs(8) moves whatever
# is in its way elsewhere and rewrites every pointer to it. OpenBSD's
# growfs got that wrong in four ways (try/upstream-bugs.md); the image's
# own (try/growfs-patches/) gets it right, and these placeholders, written
# first, make sure that what it moves is zeros and not a file anything
# reads, should that path ever fail again.
#
# newfs leaves the summary (one fragment for this image's 70 groups) in
# the first block of the data area and the root directory in the next
# one, each block with 7 fragments free: a 7-fragment file goes into
# each. The full blocks behind them take the 1M file. A group is 12960
# blocks of 16K (202.5M), so 4T are 20713 groups, whose summary of 16
# bytes each needs 162 fragments, 20 blocks. 1M is 64 blocks, room for
# the summary of about 13T. Only the root directory moves along with them.
dd if=/dev/zero of="$MNT/.growfs-reserve.0" bs=14k count=1 2>/dev/null
dd if=/dev/zero of="$MNT/.growfs-reserve.1" bs=14k count=1 2>/dev/null
dd if=/dev/zero of="$MNT/.growfs-reserve.2" bs=1m count=1 2>/dev/null
chmod 400 "$MNT"/.growfs-reserve.*

# As the installer does: after base and xbase, the /etc files they carry.
echo "sets:"
for _s in "$DIR"/sets/*.tgz; do
	echo "	${_s##*/}"
	tar -xzphf "$_s" -C "$MNT"
	case ${_s##*/} in
	base*|xbase*)
		_n=${_s##*/}
		tar -xzphf "$MNT/var/sysmerge/${_n%%base*}etc.tgz" -C "$MNT"
		;;
	esac
done
install -m 600 -o root -g wheel "$DIR/bsd" "$MNT/bsd"
install -m 600 -o root -g wheel "$DIR/bsd.rd" "$MNT/bsd.rd"
(cd "$MNT/dev" && sh ./MAKEDEV all)
rm -f "$MNT/var/run/ld.so.hints"
mkdir -p "$MNT"/usr/src "$MNT"/usr/obj "$MNT"/usr/xobj
chown root:wsrc "$MNT/usr/src"
chmod 775 "$MNT/usr/src"
chown build:wobj "$MNT/usr/obj" "$MNT/usr/xobj"
chmod 770 "$MNT/usr/obj" "$MNT/usr/xobj"
installboot -r "$MNT" "$VND"

# The objects from which reorder_kernel(8) links a new /bsd at every
# boot, and into which syspatch(8) puts the objects of a kernel erratum:
# the Try kernel's instead of OpenBSD's, which have no display driver for
# the VM. They go where the installer unpacks OpenBSD's, with the
# checksum of /bsd that reorder_kernel checks first.
rm -rf "$MNT/usr/share/relink/kernel.tgz" "$MNT/usr/share/relink/kernel"
install -d -m 700 -o root -g wheel "$MNT/usr/share/relink/kernel" \
    "$MNT/usr/share/relink/kernel/GENERIC.MP"
tar -xpf "$DIR/relink-kernel.tar" -C "$MNT/usr/share/relink/kernel/GENERIC.MP"
chown -R root:wheel "$MNT/usr/share/relink/kernel/GENERIC.MP"
echo "SHA256 (/bsd) = $(sha256 -q "$MNT/bsd")" >"$MNT/var/db/kernel.SHA256"

# What the installer writes for one disk, the network on whichever
# network device the VM has (virtio or e1000e), and UTC.
printf '%s.b none swap sw\n%s.a / ffs rw,wxallowed 1 1\n' "$DUID" "$DUID" \
    >"$MNT/etc/fstab"
echo omakasebsd >"$MNT/etc/myname"
printf '127.0.0.1\tlocalhost\n::1\t\tlocalhost\n' >"$MNT/etc/hosts"
for _if in vio0 em0; do
	printf 'inet autoconf\ninet6 autoconf\n' >"$MNT/etc/hostname.$_if"
	chmod 640 "$MNT/etc/hostname.$_if"
done
echo https://cdn.openbsd.org/pub/OpenBSD >"$MNT/etc/installurl"
ln -sf /usr/share/zoneinfo/UTC "$MNT/etc/localtime"

# The user, as the installer adds it: login class staff, group wheel.
chroot "$MNT" /usr/sbin/useradd -m -G wheel -L staff -s /bin/ksh \
    -c "OmakaseBSD" -p "$(chroot "$MNT" /usr/bin/encrypt "$PASSWORD")" \
    "$USER"

# The bundled packages, from a filesystem of their own mounted in the new
# system, as the installer has them on its media, so that nothing of them
# is left in the image.
PIMG=$TMP/packages.img
dd if=/dev/null of="$PIMG" bs=1m count=0 \
    seek=$(( $(du -sk "$DIR/packages" | cut -f1) / 1024 * 12 / 10 + 64 )) 2>/dev/null
PVND=$(vnconfig "$PIMG")
printf '/\t1M-*\t100%%\n' | disklabel -wAT- "$PVND"
newfs -q "/dev/r${PVND}a"
mount "/dev/${PVND}a" "$PKGMNT"
mkdir "$PKGMNT/packages"
cp -R "$DIR"/packages/* "$PKGMNT/packages/"
chroot "$MNT" /bin/ksh -c 'ldconfig /usr/X11R6/lib /usr/local/lib
	PKG_PATH=/mnt/packages/ \
	pkg_add -D unsigned -I -x $(</mnt/packages/install)'
chroot "$MNT" /bin/sh /mnt/packages/setup "$USER" desktop
chroot "$MNT" /bin/sh /mnt/packages/try-setup "$USER"
umount "$PKGMNT"
vnconfig -u "$PVND"
PVND=

# Nothing of the build machine or of the build: these are made at boot.
rm -f "$MNT"/etc/ssh/ssh_host_* "$MNT/etc/random.seed" \
    "$MNT/var/db/host.random" "$MNT/etc/soii.key" \
    "$MNT/etc/iked/private/local.key" "$MNT/etc/iked/local.pub" \
    "$MNT/etc/isakmpd/private/local.key" "$MNT/etc/isakmpd/local.pub" \
    "$MNT/etc/resolv.conf"
rm -rf "$MNT"/tmp/* "$MNT"/var/tmp/* "$MNT"/root/.ssh "$MNT"/var/db/dhcpleased/*
df -h "$MNT" | sed 1d

umount "$MNT"
fsck_ffs -fy "/dev/r${VND}a" >/dev/null
vnconfig -u "$VND"
VND=
echo "mktryimage: done"
