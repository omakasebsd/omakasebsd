#!/bin/sh
set -eu

cd "$(dirname "$0")"
[ "$(uname -srm)" = 'OpenBSD 8.0 amd64' ] || exit 1
export CARGO_TARGET_DIR="$PWD/target"
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
mkdir -p target/static
for lib in fido2 util crypto cbor z pthread c++abi c m execinfo compiler_rt; do
    archive=/usr/lib/lib$lib.a
    [ -f "$archive" ] || { echo "Missing $archive" >&2; exit 1; }
    ln -sf "$archive" target/static/
done
source_root=${RUST_LIBRARY_SRC:-$(rustc --print sysroot)/lib/rustlib/src/rust/library}
if [ ! -f "$source_root/std/Cargo.toml" ]; then
    source_root="$PWD/target/efi-tools/lib/rustlib/src/rust/library"
fi
[ -f "$source_root/std/Cargo.toml" ] || { echo 'Set RUST_LIBRARY_SRC to the matching rust-src library directory' >&2; exit 1; }
target=x86_64-unknown-openbsd
RUSTC_BOOTSTRAP=1 __CARGO_TESTS_ONLY_SRC_ROOT="$(realpath "$source_root")" \
    RUSTFLAGS='-Zunstable-options -Cpanic=immediate-abort' \
    cargo rustc --locked --release --target "$target" -Z build-std=std,panic_abort \
    --bin keytest -- -L native="$PWD/target/static" -C link-args='-static -lcbor -lz'
binary=target/$target/release/keytest
nm "$binary" >target/keytest.symbols
if grep -q ' pthread_stackseg_np$' target/keytest.symbols; then
    echo 'RAMDISK_CD lacks the vm.psstrings query required by pthread_stackseg_np' >&2
    exit 1
fi
readelf -ld "$binary" >target/keytest.headers
awk '/INTERP|NEEDED/ { bad=1 } /LOAD/ { load=1 } END { exit (bad || !load) }' target/keytest.headers
sha256 "$binary"
