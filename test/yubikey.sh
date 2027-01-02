#!/bin/ksh
set -eu
export PATH=/bin:/usr/bin
[[ $(id -u) != 0 ]] || exit 1
src=${OMAKASE_WORK:-$PWD/work}/src/distrib/miniroot
scratch=$(mktemp -d "$PWD/yubikey.XXXXXXXX")
trap 'cd /; rm -rf "$scratch"' EXIT
cd "$scratch"
sed -n -e '/^ask_unlock() {$/,/^}$/p' -e '/^write_respfile() {$/,/^}$/p' "$src/omakase.sh" >front
sed -n -e '/^mount_key_media() {$/,/^}$/p' -e '/^install_key_boot() {$/,/^}$/p' -e '/^encrypt_root() {$/,/^}$/p' "$src/install.sub" >back
sed -e "s@/etc/yubikey.sha256@$scratch/checksums@g;s@/tmp/i/@$scratch/@g;s@/mnt2@$scratch/media@g;s@/tmp/keyesp@$scratch/esp@g;s@/dev/console@$scratch/console@g;s@-c /dev/fido/0@-f checksums@g;s@-x /sbin/bioctl@-f checksums@g" front back >fixture
ksh -n fixture
set +u
. ./fixture
fail() { print -u2 -- "FAIL $*"; exit 1; }
err_exit() { exit 1; }
ask() { read -r resp || fail input; }
dmesg() { print -r -- "$bootlog"; }
bootlog='efi0 at bios0'
PROFILE=desktop PASSWORD=fixture ROOTPASSWORD=fixture DISKPASSPHRASE=fixture USERNAME=user MEDIA=sd0 ROOTDISK=sd1 RESPFILE=answers
mkdir -p media/yubikey
print primary >media/yubikey/BOOTX64.EFI
print child >media/yubikey/OPENBSD.EFI
printf '%s\n' '#!/bin/ksh' '[[ $1 == install && $3 == sd1a && $4 == sd2a ]] || exit 1' '[[ ! -f refuse ]] || exit 1' 'print pair >"$2"' >media/yubikey/keytest
chmod 700 media/yubikey/keytest
(cd media/yubikey && sha256 keytest BOOTX64.EFI OPENBSD.EFI) >checksums
ask_unlock <<EOF || :
no
EOF
[[ $UNLOCK == console ]] || fail default
write_respfile
grep -qx 'New passphrase = fixture' answers || fail passphrase
if (ask_unlock <<EOF
yes
no
EOF
); then fail consent; fi
ask_unlock <<EOF
yes
yes
EOF
[[ $UNLOCK == yubikey ]] || fail choice
for PROFILE in desktop server; do
	for MIRROR in '' sd2; do
		write_respfile
		grep -Fq '(k)eydisk = yubikey' answers || fail mode
		if grep -q 'New passphrase' answers; then fail fallback; fi
		if [[ -n $MIRROR ]]; then grep -q 'encrypted root disk = sd2' answers || fail mirror; fi
	done
done
reject=not-a-disk
mount() {
	case "$*" in
	*"/dev/${MEDIA}a "*)
		[[ $media_ready == yes ]] || return 1
		media_ready=no ;;
	*msdos*)
		print -r -- "$*" >>mounts
		[[ $* != *"$reject"* ]] || return 1 ;;
	esac
	return 0
}
umount() { :; }
make_dev() {
	if [[ $1 == "$MEDIA" ]]; then media_ready=yes; fi
}
md_prep_fdisk() { :; }
disklabel() { cat >/dev/null; }
get_dkdev_name() { echo "$1"; }
get_softraid_volumes() { if [[ -s KEYS.CBR ]]; then print sd3; fi; }
bioctl() { touch fallback; exit 1; }
ask() { case $1 in *unencrypted*) resp=none;; Encrypt*) resp=$mode;; *mirrors*) resp=sd2;; *) fail question;; esac; }
AI=true OMA_KEY_MEDIA=sd0 MDBOOTSR=y MDEFI=y mode=passphrase
: >console
if (encrypt_root); then fail downgrade; fi
mode=yubikey
: >refuse
if (encrypt_root); then fail enrollment; fi
[[ ! -f fallback && ! -f KEYS.CBR ]] || fail fallback
rm refuse
encrypt_root
[[ $ROOTDISK == sd3 && $KEY_DISKS == 'sd1 sd2' ]] || fail volume
if (reject=sd2i; install_key_boot); then fail 'missing mirror ESP'; fi
: >mounts
install_key_boot
for member in sd1i sd2i; do
	[[ $(grep -c "$member" mounts) == 2 ]] || fail "missing readback for $member"
done
cmp KEYS.CBR esp/efi/boot/KEYS.CBR
cmp media/yubikey/BOOTX64.EFI esp/efi/boot/BOOTX64.EFI
cmp media/yubikey/BOOTX64.EFI esp/efi/openbsd/BOOTX64.EFI
cmp media/yubikey/OPENBSD.EFI esp/efi/boot/OPENBSD.EFI
print tampered >media/yubikey/BOOTX64.EFI
if (mount_key_media); then fail checksum; fi
print 'PASS YubiKey selection, fail-closed enrollment, mirror and EFI files'
