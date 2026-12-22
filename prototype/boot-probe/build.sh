#!/bin/sh
set -eu
cd "$(dirname "$0")"
[ "$(uname -sm)" = 'OpenBSD amd64' ] || exit 1
source_root=${RUST_LIBRARY_SRC:-$(rustc --print sysroot)/lib/rustlib/src/rust/library}
if [ ! -f "$source_root/core/Cargo.toml" ]; then
    source_root="$PWD/../yubikey/target/efi-tools/lib/rustlib/src/rust/library"
fi
[ -f "$source_root/core/Cargo.toml" ] || { echo 'Set RUST_LIBRARY_SRC to the matching Rust library source directory' >&2; exit 1; }
export CARGO_TARGET_X86_64_UNKNOWN_UEFI_LINKER=${CARGO_TARGET_X86_64_UNKNOWN_UEFI_LINKER:-/usr/local/llvm22/bin/lld-link}
export CARGO_TARGET_DIR="$PWD/target"
cargo test --locked
RUSTC_BOOTSTRAP=1 __CARGO_TESTS_ONLY_SRC_ROOT="$(realpath "$source_root")" \
    cargo build --locked -Z build-std=core --release --target x86_64-unknown-uefi
binary=target/x86_64-unknown-uefi/release/omakaseboot-probe.efi
llvm-readobj --file-headers "$binary" >target/headers.txt
awk '/Machine: IMAGE_FILE_MACHINE_AMD64/ { cpu=1 }
     /Subsystem: IMAGE_SUBSYSTEM_EFI_APPLICATION/ { efi=1 }
     END { exit !(cpu && efi) }' target/headers.txt
stage=$(mktemp -d "$PWD/target/stage.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/root/EFI/BOOT"
cp "$binary" "$stage/root/EFI/BOOT/BOOTX64.EFI"
makefs -t msdos -s 32m -o fat_type=16 "$stage/probe.img" "$stage/root"
cp "$binary" target/omakaseboot-probe.efi
mv "$stage/probe.img" target/probe.img
sha256 target/omakaseboot-probe.efi target/probe.img
