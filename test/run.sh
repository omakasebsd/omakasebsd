#!/bin/sh
#
# Install into a QEMU VM over the serial console and boot the result.
#
# usage: run.sh [install | boot | all | mirror | server | server2 | serverdisk |
#                upstream]
#
#   install   Boot the OmakaseBSD install image, answer the installer's
#             questions and let it install a desktop onto a fresh disk.
#   boot      Boot the installed disk, unlock it, log in and check that the
#             root disk is a softraid CRYPTO volume.
#   all       install, then boot (default).
#   mirror    Install onto two disks of the same size, taking the default
#             answer of the disk question, the mirror. Boot the result and
#             check that the root disk is a softraid RAID 1C volume, then
#             boot the second disk alone and check that the system comes
#             up on the degraded volume.
#   server    Install a server with a hostname, a fixed network
#             configuration, an ssh key and /data unlocked over ssh, on part
#             of the one disk. Boot it without a passphrase and check that
#             it has xbase but no Xorg, only the server packages, sshd(8)
#             enabled, the hostname and network configuration, the key, no
#             passwords over ssh, and that unlock-data unlocks /data.
#   server2   The same with two disks of the same size, which a server
#             always mirrors: the system on an unencrypted RAID 1, /data on
#             an encrypted RAID 1C. Then boot the second disk alone and
#             check that the system comes up and unlocks /data, degraded.
#   serverdisk
#             The same with two disks of different sizes: the system on the
#             first, /data on the second.
#   upstream  Baseline: unattended, encrypted install of the stock OpenBSD
#             install image from a response file, then boot.
#
# Environment:
#   OMAKASE_IMAGE      image for 'install' (default: the one build/image.sh
#                      makes)
#   OMAKASE_HTTP_PORT  host port serving the response file for 'upstream'
#                      (default: see scripts/lib.sh)
#   OMAKASE_NET        'user' (default) for a wired network card with link, or
#                      'none' for a VM without network interfaces
#   OMAKASE_FIRMWARE   'bios' (default) or 'uefi'; use the same value for
#                      'install' and the 'boot' that follows it
#
# Logs go to work/test/; test/watch.sh follows them. Without hardware
# virtualization (e.g. on an Apple Silicon Mac) the VM is emulated and slow.

ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/scripts/lib.sh"
. "$ROOT/scripts/qemu.sh"

T=$WORK/test
DISK=$T/disk.qcow2
DISK2=$T/disk2.qcow2
DISKS=$DISK
IMAGE=${OMAKASE_IMAGE:-$WORK/out/omakasebsd$OSREV.img}
PORT=$OMAKASE_HTTP_PORT
FIRMWARE=${OMAKASE_FIRMWARE:-bios}
case ${OMAKASE_NET:-user} in
user)	NET='-netdev user,id=net0 -device virtio-net-pci,netdev=net0';;
none)	NET='-nic none';;
*)	die "OMAKASE_NET must be 'user' or 'none'";;
esac

# Throwaway credentials of the test VM. The one password is the disk
# passphrase and the password of root and of the user.
export OMAKASE_TEST_PASSWORD='correct horse battery staple'
TEST_USER=chef

# The packages the installer is expected to have installed. Stock OpenBSD,
# the 'upstream' baseline, has none.
export OMAKASE_TEST_PACKAGES="$BUNDLED_PACKAGES_DESKTOP"

# With a network, the installer installs the binary patches of the release:
# none may be missing. Stock OpenBSD only lists them on the first boot.
[ "${OMAKASE_NET:-user}" = user ] && export OMAKASE_TEST_SYSPATCH=1

# QEMU allocates the guest's 2G of memory up front, more than the soft data
# size limit of a login class such as staff (1536M) allows.
ulimit -d "$(ulimit -Hd)"

for _t in $QEMU qemu-img expect python3 curl; do
	command -v $_t >/dev/null 2>&1 || die "$_t not found"
done
case $FIRMWARE in
bios)	;;
uefi)	[ -f "$(qemu_uefi_code)" ] || die "QEMU's UEFI firmware not found";;
*)	die "OMAKASE_FIRMWARE must be 'bios' or 'uefi'";;
esac

# Print the QEMU arguments to boot the target disks $DISKS, or with an
# install image $1, to boot that with the target disks as first disks (sd0,
# sd1). The BIOS only boots the disk with the lowest boot index.
qemu_args() {
	[ $FIRMWARE = bios ] || echo "-drive if=pflash,format=raw,readonly=on,file=$(qemu_uefi_code)
	    -drive if=pflash,format=raw,file=$T/uefi-vars.fd"
	echo "$(qemu_accel) -m 2048 -smp 2 -nographic -no-reboot
	    -device virtio-rng-pci
	    $NET"
	_i=1
	for _d in $DISKS; do
		echo "-drive if=none,id=hd$_i,format=qcow2,file=$_d
		    -device virtio-blk-pci,drive=hd$_i,bootindex=$_i"
		_i=$((_i + 1))
	done
	[ $# -eq 0 ] ||
		echo "-drive if=none,id=inst,format=raw,readonly=on,file=$1
		    -device virtio-blk-pci,drive=inst,bootindex=0"
}

# Create empty target disks $DISKS and, for UEFI, an empty variable store.
# The first disk is $DISK_SIZE large, 20G by default, the second $DISK2_SIZE,
# the same as the first by default.
new_disks() {
	mkdir -p "$T"
	rm -f "$DISK" "$DISK2" "$T/uefi-vars.fd"
	for _d in $DISKS; do
		_size=${DISK_SIZE:-20G}
		[ "$_d" = "$DISK2" ] && _size=${DISK2_SIZE:-$_size}
		qemu-img create -q -f qcow2 "$_d" $_size
	done
	[ $FIRMWARE = bios ] ||
		cp "$(dirname "$(qemu_uefi_code)")/edk2-i386-vars.fd" \
		    "$T/uefi-vars.fd"
}

# Install onto $DISKS, giving answer $1 to the disk question, which is only
# asked if there is more than one disk, and $2 ('desktop' by default) to the
# question what to install.
install() {
	[ -f "$IMAGE" ] || die "$IMAGE not found; run build/image.sh"

	# On a 20G disk the installer's automatic layout makes /usr/local
	# 1.9G, too small for the desktop packages (Firefox alone takes
	# about 700M). At 40G it is big enough.
	[ "${2:-desktop}" = desktop ] && DISK_SIZE=${DISK_SIZE:-40G}
	new_disks
	# shellcheck disable=SC2046
	expect "$ROOT/test/install.exp" "$T/install.log" "$TEST_USER" "${1-}" \
	    "${2:-desktop}" $QEMU $(qemu_args "$IMAGE")
}

upstream_install() {
	_img=$OPENBSD_ARCH/install$OSREV.img
	"$ROOT/scripts/fetch.sh" "$_img"

	new_disks
	# Questions that are not listed get the installer's default answer.
	# Upstream's install image carries no SHA256.sig for its sets (the
	# image as a whole is signed instead, and fetch.sh has checked it),
	# so the installer cannot verify them and has to be told to carry on.
	mkdir -p "$T/http"
	# Use umask 077 to protect the response file containing passwords
	(umask 077 && cat >"$T/http/install.conf" <<EOF
	System hostname = omakase
	Password for root account = $OMAKASE_TEST_PASSWORD
	Change the default console to com0 = yes
	Setup a user = $TEST_USER
	Password for user $TEST_USER = $OMAKASE_TEST_PASSWORD
	What timezone are you in = UTC
	Which disk is the root disk = sd0
	Encrypt the root disk with a (p)assphrase or (k)eydisk = passphrase
	New passphrase = $OMAKASE_TEST_PASSWORD
	Location of sets = disk
	Is the disk partition already mounted = no
	Which disk contains the install media = sd1
	Which sd1 partition has the install sets = a
	Continue without verification = yes
EOF
	)
	httpd_start "$T/http" "$PORT" install.conf
	trap 'kill $HTTPD_PID 2>/dev/null' EXIT

	# shellcheck disable=SC2046
	expect "$ROOT/test/autoinstall.exp" "$T/install.log" \
	    "http://10.0.2.2:$PORT/install.conf" \
	    $QEMU $(qemu_args "$DL/$_img")

	kill $HTTPD_PID 2>/dev/null
	trap - EXIT
}

# Boot $DISKS and expect the root disk to be a softraid volume of level $1
# in state $2. The console log goes to $3.
boot() {
	for _d in $DISKS; do
		[ -f "$_d" ] || die "$_d not found; run the install first"
	done

	# shellcheck disable=SC2046
	expect "$ROOT/test/boot.exp" "$T/${3:-boot.log}" "${1:-CRYPTO}" \
	    "${2:-Online}" $QEMU $(qemu_args)
}

mirror() {
	DISKS="$DISK $DISK2"
	install ''
	boot RAID1C Online
	DISKS=$DISK2
	boot RAID1C Degraded boot-degraded.log
}

# Install a server and boot it. The desktop packages that a server does not
# get must be missing. $1 is the answer to the disk question. With $2
# 'mirror', the server has two disks of the same size: the system is an
# unencrypted RAID 1 and /data a RAID 1C on them, and it boots, and unlocks
# /data, with the second disk alone too. Otherwise /data is a CRYPTO volume.
server() {
	OMAKASE_TEST_PACKAGES=$BUNDLED_PACKAGES_SERVER
	OMAKASE_TEST_NO_PACKAGES=
	for _p in $BUNDLED_PACKAGES_DESKTOP; do
		case " $BUNDLED_PACKAGES_SERVER " in
		*" $_p "*)	;;
		*)		OMAKASE_TEST_NO_PACKAGES="$OMAKASE_TEST_NO_PACKAGES $_p";;
		esac
	done
	# QEMU's user network: the guest's address, the gateway, the IPv6
	# prefix it routes, a link-local gateway as at many hosting providers,
	# and its DNS server. A throwaway key; it never logs in.
	OMAKASE_TEST_NET='10.0.2.15/24 10.0.2.2 fec0::15/64 fe80::2 10.0.2.3'
	rm -f "$T/id_test" "$T/id_test.pub"
	mkdir -p "$T"
	ssh-keygen -q -t ed25519 -N '' -C omakase-test -f "$T/id_test"
	OMAKASE_TEST_SSHKEY=$(cat "$T/id_test.pub")
	export OMAKASE_TEST_SERVER=1 OMAKASE_TEST_NO_PACKAGES OMAKASE_TEST_NET \
	    OMAKASE_TEST_SSHKEY OMAKASE_TEST_UNLOCK=ssh \
	    OMAKASE_TEST_HOSTNAME=build.example.org
	if [ "${2-}" = mirror ]; then
		export OMAKASE_TEST_DATA=RAID1C
		install "${1-}" server
		boot RAID1 Online
		DISKS=$DISK2
		boot RAID1 Degraded boot-degraded.log
	else
		export OMAKASE_TEST_DATA=CRYPTO
		install "${1-}" server
		boot none
	fi
}

case ${1-all} in
install)	install;;
boot)		boot;;
all)		install; boot;;
mirror)		mirror;;
server)		server;;
server2)	DISKS="$DISK $DISK2"; server '' mirror;;
serverdisk)	DISKS="$DISK $DISK2"; DISK2_SIZE=24G; server sd0;;
upstream)	unset OMAKASE_TEST_PACKAGES OMAKASE_TEST_SYSPATCH
		upstream_install; boot;;
*)		die "usage: run.sh [install | boot | all | mirror | server | server2 | serverdisk | upstream]";;
esac
