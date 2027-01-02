#!/bin/sh
#
# Collect the packages that are bundled on the install image, in
# work/packages/<arch>/: those named by BUNDLED_PACKAGES_DESKTOP and
# BUNDLED_PACKAGES_SERVER in upstream.conf and everything they depend on.
#
# usage: packages.sh
#
# Runs on an OmakaseBSD machine, as a normal user, and installs nothing.
# Packages of our own ports must already be in work/packages/<arch>/ours/;
# scripts/ports.sh puts them there. The others are fetched from the release's
# package directory on the OpenBSD mirror into work/packages/<arch>/deps/,
# and each one is checked against OpenBSD's package key with signify(1).
#
# The dependencies are followed through the packing lists: every "@depend"
# line names the package that satisfies it by default, and for a release
# that is exactly the file on the mirror. pkg_add(1) is not used for this:
# even with -n it compares against the files and libraries of the machine it
# runs on, and gives up on one that has packages installed.

ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/scripts/lib.sh"

P=$WORK/packages/$OPENBSD_ARCH
MIRROR=$(cat /etc/installurl)/$OPENBSD_VERSION/packages/$OPENBSD_ARCH
KEY=/etc/signify/openbsd-$OSREV-pkg.pub
T=$P/deps.tmp

# The Try OmakaseBSD build (try/README.md) differs in two ways:
# - the mirror names its arm64 directory after machine -a, aarch64;
# - a package of ours may have been built again under a new version (a
#   REVISION bump) after packages that depend on it, whose @depend still
#   names the old version: file_of takes ours of the same stem
#   (ours_rebuilt).
if try_build; then
	MIRROR=$(cat /etc/installurl)/$OPENBSD_VERSION/packages/$(machine -a)
fi

# Print the path of our package with the stem of package $1, if there is
# exactly one; fail if not.
ours_rebuilt() {
	_ours=$(cd "$P/ours" && ls | sed -n "/^$(echo "$1" |
	    sed 's/-[0-9][^-]*$//')-[0-9][^-]*\.tgz\$/p")
	[ "$(echo "$_ours" | wc -w)" -eq 1 ] || return 1
	echo "$P/ours/$_ours"
}

need_native
ls "$P"/ours/*.tgz >/dev/null 2>&1 || die "no packages in $P/ours"

rm -rf "$T"
mkdir "$T"
trap 'rm -rf "$T"' EXIT

ftp -V -o "$T/index.txt" "$MIRROR/index.txt" || die "no package list at $MIRROR"

# Print the name, without ".tgz", of the package with stem $1: ours if we
# build it, else the one on the mirror, without flavors.
by_stem() {
	# Validate stem: only alphanumeric, dash, underscore, dot (for version)
	case "$1" in
	*[!a-zA-Z0-9._-]*) die "invalid package stem: $1";;
	esac
	_n=$(cd "$P/ours" && ls | sed -n "/^$1-[0-9][^-]*\.tgz\$/s/\.tgz\$//p")
	[ -n "$_n" ] ||
		_n=$(awk '{ print $NF }' "$T/index.txt" |
		    sed -n "/^$1-[0-9][^-]*\.tgz\$/s/\.tgz\$//p")
	[ "$(echo "$_n" | wc -w)" -eq 1 ] ||
		die "no single package for '$1': $(echo $_n)"
	# Validate extracted name: must match expected stem
	case "$_n" in
	"$1"-[0-9]*) ;;
	*) die "extracted package name does not match stem '$1': $_n";;
	esac
	echo "$_n"
}

# Print the path of package $1, fetching and verifying it if it is not ours.
file_of() {
	if [ -f "$P/ours/$1.tgz" ]; then
		echo "$P/ours/$1.tgz"
		return
	fi
	if try_build && _f=$(ours_rebuilt "$1"); then
		echo "$_f"
		return
	fi
	if [ ! -f "$T/$1.tgz" ]; then
		ftp -V -o "$T/$1.tgz" "$MIRROR/$1.tgz" >&2 ||
			die "cannot fetch $1.tgz from $MIRROR"
		signify -Vz -q -p "$KEY" -x "$T/$1.tgz" -m /dev/null ||
			die "bad signature on $1.tgz"
	fi
	echo "$T/$1.tgz"
}

# quirks is what pkg_add(1) looks for first, whatever it installs.
: >"$T/todo"
# shellcheck disable=SC2086
for _s in quirks $(printf '%s\n' $BUNDLED_PACKAGES_DESKTOP \
    $BUNDLED_PACKAGES_SERVER | sort -u); do
	by_stem "$_s" >>"$T/todo"
done
: >"$T/seen"
while [ -s "$T/todo" ]; do
	_p=$(sed -n 1p "$T/todo")
	sed 1d "$T/todo" >"$T/todo.new"
	mv "$T/todo.new" "$T/todo"
	grep -qxF "$_p" "$T/seen" && continue
	echo "$_p" >>"$T/seen"
	_f=$(file_of "$_p")
	# Ours are not signed; the others have just been verified.
	pkg_info -D unsigned -f "$_f" | sed -n 's/^@depend [^:]*:[^:]*:\(.*\)$/\1/p' \
	    >>"$T/todo"
done

rm -f "$T/index.txt" "$T/todo" "$T/seen"
ls "$T"/*.tgz >/dev/null 2>&1 || die "no packages were fetched"
rm -rf "$P/deps"
mv "$T" "$P/deps"
trap - EXIT
echo "$(ls "$P/deps" | wc -l | tr -d ' ') packages in $P/deps"
