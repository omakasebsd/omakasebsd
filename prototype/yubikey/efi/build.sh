#!/bin/sh
set -eu

cd "$(dirname "$0")"
[ "$(uname -sm)" = 'OpenBSD amd64' ] || exit 1
version=$(rustc --version | cut -d' ' -f2)
source_root=${RUST_LIBRARY_SRC:-$(rustc --print sysroot)/lib/rustlib/src/rust/library}
if [ ! -f "$source_root/core/Cargo.toml" ]; then
    source_root="$PWD/../target/efi-tools/lib/rustlib/src/rust/library"
fi
if [ ! -f "$source_root/core/Cargo.toml" ]; then
    echo "Set RUST_LIBRARY_SRC to the rust-src-$version library directory" >&2
    exit 1
fi
source_root=$(realpath "$source_root")
linker=${CARGO_TARGET_X86_64_UNKNOWN_UEFI_LINKER:-/usr/local/llvm22/bin/lld-link}
[ -x "$linker" ] || { echo "Missing COFF linker: $linker" >&2; exit 1; }
export CARGO_TARGET_X86_64_UNKNOWN_UEFI_LINKER="$linker"
export CARGO_TARGET_DIR="$PWD/target"
case $#:${1:-} in
    0:) ;;
    1:production)
        set -- --features production
        loader=${OMAKASE_LOADER:-$PWD/../../../work/loader/OPENBSD.EFI}
        [ -s "$loader" ] || { echo "Missing OpenBSD loader: $loader" >&2; exit 1; }
        OMAKASE_LOADER_SHA256=$(sha256 -q "$loader")
        export OMAKASE_LOADER_SHA256
        ;;
    *) echo 'usage: sh build.sh [production]' >&2; exit 1 ;;
esac
cargo test --locked "$@"
RUSTC_BOOTSTRAP=1 __CARGO_TESTS_ONLY_SRC_ROOT="$source_root" \
    cargo build --locked "$@" -Z build-std=core --release --target x86_64-unknown-uefi
binary=target/x86_64-unknown-uefi/release/unlock-efi.efi
llvm-readobj --file-headers "$binary" >target/headers.txt
awk '/Machine: IMAGE_FILE_MACHINE_AMD64/ { machine=1 }
    /Subsystem: IMAGE_SUBSYSTEM_EFI_APPLICATION/ { application=1 }
    END { exit !(machine && application) }' target/headers.txt
stage=$(mktemp -d "$PWD/target/stage.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
if [ "$#" -ne 0 ]; then
    cp "$binary" "$stage/BOOTX64.EFI"
    digest=$(sha256 -q "$stage/BOOTX64.EFI")
    sed "s/@SHA256@/$digest/" update.sh >"$stage/update.sh"
    ksh -n "$stage/update.sh"
    mv "$stage/BOOTX64.EFI" target/BOOTX64.EFI
    mv "$stage/update.sh" target/update.sh
    sha256 target/BOOTX64.EFI
    exit 0
fi
mkdir -p "$stage/root/EFI/BOOT"
cp "$binary" "$stage/root/EFI/BOOT/BOOTX64.EFI"
makefs -t msdos -s 32m -o fat_type=16 \
    "$stage/probe.img" "$stage/root"
mv "$stage/probe.img" target/probe.img
sha256 "$binary" target/probe.img
