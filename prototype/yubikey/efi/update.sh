#!/bin/ksh
set -eu
export PATH=/bin:/sbin:/usr/bin:/usr/sbin
umask 077

fail() {
	print -u2 -r -- "$*"
	exit 1
}

[[ $# == 1 && $1 == @(sd|wd)+([0-9]) ]] || fail 'Usage: ksh update.sh sd0'
disk=$1
device=/dev/${disk}i
esp=/tmp/esp.$$
expected='@SHA256@'
case $0 in
*/*) cd "${0%/*}" ;;
esac
[[ -s BOOTX64.EFI && $(sha256 -q BOOTX64.EFI) == "$expected" ]] ||
	fail 'Wrong or damaged BOOTX64.EFI. Use the matching production update.sh.'
(cd /dev && sh MAKEDEV "$disk") || fail "Cannot create devices for $disk"
disklabel "$disk" | grep -Eq '^[[:space:]]*i:.*[[:space:]]MSDOS([[:space:]]|$)' ||
	fail "No FAT EFI partition on $disk"
mkdir "$esp"
mounted=no
cleanup() {
	if [[ $mounted == yes ]]; then
		umount "$esp" || fail "Cannot unmount $esp. Do not remove media."
	fi
	rm -d "$esp"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
mount_esp() {
	mount -t msdos -o "$1,nodev,nosuid" "$device" "$esp" || fail "Cannot mount $device"
	mounted=yes
}
unmount_esp() {
	sync
	umount "$esp" || fail "Cannot unmount $esp"
	mounted=no
}
verify() {
	[[ -s $1 && $(sha256 -q "$1") == "$2" ]] || fail "Verification failed: $1"
}
mount_esp ro
root=$esp/efi
files='boot/KEYS.CBR boot/OPENBSD.EFI boot/BOOTX64.EFI openbsd/BOOTX64.EFI'
for file in $files; do
	[[ -s $root/$file ]] || fail "Missing $file. Not a YubiKey installation."
done
print -r -- "Target: $device"
disklabel "$disk" | grep -E '^(label|duid|total sectors):'
print -r -- "New BOOTX64.EFI: $expected"
print -n -r -- "Type $disk to back up and replace both EFI loaders: "
read -r answer
[[ $answer == "$disk" ]] || fail 'Cancelled. No changes made.'
backup=backup-$(date +%Y%m%d-%H%M%S)
mkdir "$backup" || fail 'Need a writable update USB stick for the backup.'
mkdir "$backup/boot" "$backup/openbsd"
for file in $files; do
	cp "$root/$file" "$backup/$file"
	verify "$backup/$file" "$(sha256 -q "$root/$file")"
done
print -r -- "Backup on update USB: $backup"
unmount_esp
mount_esp rw
for file in $files; do
	verify "$root/$file" "$(sha256 -q "$backup/$file")"
done
for dir in boot openbsd; do
	stage=$root/$dir/BOOTNEW.EFI
	[[ ! -e $stage ]] || fail "Already exists: $stage"
	cp BOOTX64.EFI "$stage"
	verify "$stage" "$expected"
done
sync
for dir in boot openbsd; do
	mv -f "$root/$dir/BOOTNEW.EFI" "$root/$dir/BOOTX64.EFI"
done
unmount_esp
mount_esp ro
for dir in boot openbsd; do
	verify "$root/$dir/BOOTX64.EFI" "$expected"
done
for file in boot/KEYS.CBR boot/OPENBSD.EFI; do
	verify "$root/$file" "$(sha256 -q "$backup/$file")"
done
unmount_esp
print 'Both EFI loaders verified. KEYS.CBR and OPENBSD.EFI unchanged.'
