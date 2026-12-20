#!/bin/sh

ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/scripts/lib.sh"
need_native
[ "$OPENBSD_ARCH" = amd64 ] || die 'YubiKey boot requires amd64'
P=$ROOT/prototype/yubikey
T=$WORK/yubikey
sh "$ROOT/build/yubikey-kernel.sh"
sh "$P/loader/build.sh" "$DL/sys.tar.gz"
sh "$P/efi/build.sh" production
sh "$P/build-install.sh"
mkdir -p "$T/files"
cp "$P/target/x86_64-unknown-openbsd/release/keytest" "$T/files/keytest"
cp "$P/efi/target/BOOTX64.EFI" "$ROOT/work/loader/OPENBSD.EFI" "$T/files/"
(cd "$T/files" && sha256 keytest BOOTX64.EFI OPENBSD.EFI)
