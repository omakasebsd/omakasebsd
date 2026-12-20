#!/bin/sh
set -eu
cd "$(dirname "$0")"
here=$PWD
root=$(realpath ../../..)
[ "$(uname -srm)" = 'OpenBSD 8.0 amd64' ] || exit 1
archive=$(realpath "${1:-$root/work/dl/8.0/sys.tar.gz}")
pin=$root/upstream/8.0
work=$root/work/loader
mkdir -p "$work"
scratch=$(mktemp -d "$work/build.XXXXXXXX")
trap 'rm -rf "$scratch"' EXIT
signify -Ve -p "$pin/openbsd-80-base.pub" -x "$pin/SHA256.sig" -m "$scratch/checksums"
expected=$(awk '$2 == "(sys.tar.gz)" {print $4}' "$scratch/checksums")
[ "$(sha256 -q "$archive")" = "$expected" ] || { echo 'Wrong sys.tar.gz' >&2; exit 1; }
tar -C "$scratch" -xzf "$archive"
cd "$scratch/sys/arch/amd64/stand/efiboot/bootx64"
make -s -j4 softraid.o efidev.o boot.o open.o bcrypt_pbkdf.o blowfish.o \
    sha2.o sha1.o rijndael.o hmac_sha1.o pkcs5_pbkdf2.o

redirect() {
    obj=$1; shift
    for pair do
        nm -u "$obj.o" | grep -qx "${pair%=*}"
        llvm-objcopy --redefine-sym "$pair" "$obj.o"
    done
}
redirect softraid cngetc=secret_getc printf=no_prompt idle_poweroff=no_idle
redirect boot devboot=select_volume
redirect efidev sr_crypto_unlock_volume=deny_unlock
redirect open devopen=selected_open

export RUSTC_BOOTSTRAP=hook
rustc --edition 2021 --crate-name hook --crate-type lib --emit obj -O \
    -C panic=abort -C no-redzone=yes -C relocation-model=pic "$here/hook.rs" -o hook.o
make -s -j4 LDADD=hook.o BOOTX64.EFI
llvm-readobj --file-headers BOOTX64.EFI > headers
awk '/Machine: IMAGE_FILE_MACHINE_AMD64/ { cpu=1 }
    /Subsystem: IMAGE_SUBSYSTEM_EFI_APPLICATION/ { efi=1 }
    END { exit !(cpu && efi) }' headers
llvm-readobj --relocations BOOTX64.so > relocs
if grep 'R_X86_64_' relocs | grep -v 'R_X86_64_RELATIVE '; then exit 1; fi

llvm-objdump -d BOOTX64.EFI > disassembly
for hook in select_volume deny_unlock selected_open secret_getc no_idle no_prompt; do
    grep -q "callq.*<$hook>" disassembly
done

for obj in softraid pkcs5_pbkdf2; do
    llvm-objcopy --redefine-sym alloc=test_alloc --redefine-sym free=test_free \
        "$obj.o" "test_$obj.o"
done
ar rcs libfixture.a test_softraid.o test_pkcs5_pbkdf2.o bcrypt_pbkdf.o \
    blowfish.o sha2.o sha1.o rijndael.o hmac_sha1.o
rustc --edition 2021 --crate-name hook --test "$here/hook.rs" -L . -l static=fixture -o check
./check
mv BOOTX64.EFI "$work/OPENBSD.EFI"
sha256 "$work/OPENBSD.EFI"
