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
cargo rustc --locked --release --bin keytest -- -L native="$PWD/target/static" \
    -C link-args='-static -lcbor -lz'
binary=target/release/keytest
readelf -ld "$binary" >target/keytest.headers
awk '/INTERP|NEEDED/ { bad=1 } /LOAD/ { load=1 } END { exit (bad || !load) }' target/keytest.headers
sha256 "$binary"
