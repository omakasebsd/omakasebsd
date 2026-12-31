# Shared settings and helpers. Sourced by the other scripts, which set ROOT.

set -eu

. "$ROOT/upstream.conf"

# The architecture to build for is upstream.conf's, unless OMAKASE_ARCH
# names another: arm64 for the Try OmakaseBSD image, built in an
# OpenBSD/arm64 VM (try/README.md).
OPENBSD_ARCH=${OMAKASE_ARCH:-$OPENBSD_ARCH}

# True for the Try OmakaseBSD build, which setting OMAKASE_ARCH selects.
# The few places where that build differs ask this, each in one block;
# without OMAKASE_ARCH every script runs the commands it ran before.
try_build() {
	[ -n "${OMAKASE_ARCH-}" ]
}

OSREV=$(echo "$OPENBSD_VERSION" | tr -d .)
WORK=${OMAKASE_WORK:-$ROOT/work}
DL=$WORK/dl/$OPENBSD_VERSION
PINNED=$ROOT/upstream/$OPENBSD_VERSION
SRC=$WORK/src

# Host port for serving response files to the test VM. The default is
# derived from the path of the checkout, so that several checkouts (e.g. git
# worktrees) can test on one machine at once. Set OMAKASE_HTTP_PORT to
# override and use a random or fixed port as needed.
_h=$(printf %s "$ROOT" | cksum | cut -d' ' -f1)
: "${OMAKASE_HTTP_PORT:=$((8800 + _h % 500))}"

die() {
	echo "${0##*/}: $*" >&2
	exit 1
}

# Builds run natively: stop unless this is an OpenBSD system of the release
# and architecture named in upstream.conf, which an OmakaseBSD machine is.
need_native() {
	[ "$(uname -s)" = OpenBSD ] ||
		die "this runs on an OmakaseBSD machine, not on $(uname -s)"
	[ "$(uname -r)" = "$OPENBSD_VERSION" ] ||
		die "this machine runs $(uname -r), the build is for $OPENBSD_VERSION"
	[ "$(machine)" = "$OPENBSD_ARCH" ] ||
		die "this machine is $(machine), the build is for $OPENBSD_ARCH"
}

# Run a command as root, with doas(1) unless we are root already.
as_root() {
	if [ "$(id -u)" -eq 0 ]; then
		"$@"
	else
		doas "$@"
	fi
}

# Print the SHA256 hash of file $1.
sha256_of() {
	if command -v sha256 >/dev/null 2>&1; then
		sha256 -q "$1"
	elif command -v sha256sum >/dev/null 2>&1; then
		sha256sum "$1" | cut -d' ' -f1
	else
		shasum -a 256 "$1" | cut -d' ' -f1
	fi
}

# Print the hash recorded for file $2 in the signed checksum file $1.
pinned_hash() {
	sed -n "s/^SHA256 ($2) = //p" "$1"
}

# Print the file names of the firmware packages for drivers $* (default: all
# bundled ones), as "firmware/<file>".
firmware_files() {
	[ $# -gt 0 ] || set -- $BUNDLED_FIRMWARE $BUNDLED_FIRMWARE_SYSTEM
	for _d in "$@"; do
		_n=$(sed -n "s/^SHA256 (\($_d-firmware-[^)]*\)) = .*/\1/p" \
		    "$PINNED/firmware/SHA256.sig")
		[ -n "$_n" ] || die "no firmware package for $_d"
		echo "firmware/$_n"
	done
}
