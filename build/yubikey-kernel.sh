#!/bin/sh

ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/scripts/lib.sh"
need_native
[ "$OPENBSD_ARCH" = amd64 ] || die 'YubiKey boot requires amd64'
"$ROOT/scripts/fetch.sh" sys.tar.gz
T=$WORK/yubikey
K=$T/RAMDISK_CD
mkdir -p "$T"
stamp=$(cat "$PINNED/SHA256.sig" "$0" | sha256_of /dev/stdin)
if [ ! -f "$T/bsd" ] || [ "$(cat "$T/stamp" 2>/dev/null)" != "$stamp" ]; then
	rm -rf "$T/sys" "$K" "$T/stamp"
	tar -xzf "$DL/sys.tar.gz" -C "$T"
	cp "$T/sys/arch/amd64/conf/RAMDISK_CD" "$T/config"
	printf '\nfido* at uhidev?\n' >>"$T/config"
	config -b "$K" -s "$T/sys" "$T/config"
	(cd "$K" && make -s -j"$(sysctl -n hw.ncpuonline)") >"$T/kernel.log" 2>&1 ||
		die "installer kernel build failed, see $T/kernel.log"
	objcopy -g -x -R .comment -R .SUNW_ctf -K rd_root_size -K rd_root_image \
	    "$K/bsd" "$T/bsd"
	echo "$stamp" >"$T/stamp"
fi
