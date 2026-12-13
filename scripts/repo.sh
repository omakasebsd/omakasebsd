#!/bin/sh
#
# The package repository at pkg.omakasebsd.org, served by GitHub Pages from
# the public repository omakasebsd/pkg. It is laid out like an OpenBSD
# mirror, <release>/packages/<arch>/, which is where installed systems look:
# PKG_PATH=http://pkg.omakasebsd.org/%v/packages/%a/:installpath
#
# usage: repo.sh [build | fetch | sign | publish]
#
#   build    Copy ports/ to the build host and build them there, in the
#            background. Needs doas(1). Progress: /home/build.log on the host.
#   fetch    Copy the packages of the ports in ports/ from the build host.
#   sign     Sign them on the build host; asks for the key's passphrase.
#   publish  Put the signed packages into the repository, write the indexes
#            and push. Without packages, only the index pages are written.
#
# The repository keeps a single commit, so old packages do not pile up.
#
# Environment:
#   OMAKASE_BUILD_HOST  ssh name of the OpenBSD machine (build, fetch, sign)
#   OMAKASE_SSH_CONFIG  ssh_config file to use for it
#   OMAKASE_PKG_DIR     directory on the build host with packages built elsewhere;
#                       fetch takes all of them instead of asking the ports
#   OMAKASE_SIGN_KEY    secret key on that machine
#                       (default: /etc/signify/omakasebsd-<rev>-pkg.sec)
#   OMAKASE_PKG_ARCH    package architecture (default: OPENBSD_ARCH)
#   OMAKASE_PKG_REMOTE  git remote of the repository

ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/scripts/lib.sh"

DOMAIN=pkg.omakasebsd.org
ARCH=${OMAKASE_PKG_ARCH:-$OPENBSD_ARCH}
REMOTE=${OMAKASE_PKG_REMOTE:-git@github.com:omakasebsd/pkg.git}
KEY=${OMAKASE_SIGN_KEY:-/etc/signify/omakasebsd-$OSREV-pkg.sec}
UNSIGNED=$WORK/repo/unsigned/$OPENBSD_VERSION/$ARCH
SIGNED=$WORK/repo/signed/$OPENBSD_VERSION/$ARCH

on_host() {
	ssh ${OMAKASE_SSH_CONFIG:+-F "$OMAKASE_SSH_CONFIG"} "$@"
}

copy() {
	scp -q ${OMAKASE_SSH_CONFIG:+-F "$OMAKASE_SSH_CONFIG"} "$@"
}

build() {
	_h=$(host)
	# doas(1) asks for the password on a terminal, so the one call that
	# needs root gets one (-t). What it needs is copied before: data piped
	# through a terminal does not arrive intact.
	_d=$(on_host "$_h" 'mktemp -d /tmp/omakase-build.XXXXXXXXXX')
	(cd "$ROOT/ports" && COPYFILE_DISABLE=1 tar cf - --exclude README.md .) |
		on_host "$_h" "cat >$_d/ports.tar"
	copy "$ROOT/scripts/portvm-build.sh" "$_h:$_d/"
	on_host -t "$_h" "doas sh -c 'mkdir -p /usr/ports/mystuff &&
	    tar -xo -f $_d/ports.tar -C /usr/ports/mystuff &&
	    install -m 644 $_d/portvm-build.sh /home/ && rm -rf $_d &&
	    (nohup sh /home/portvm-build.sh >/home/build.log 2>&1 </dev/null &)'"
}

host() {
	[ -n "${OMAKASE_BUILD_HOST-}" ] || die "set OMAKASE_BUILD_HOST"
	echo "$OMAKASE_BUILD_HOST"
}

fetch() {
	_h=$(host)
	if [ -n "${OMAKASE_PKG_DIR-}" ]; then
		rm -rf "$UNSIGNED"
		mkdir -p "$UNSIGNED"
		copy "$_h:$OMAKASE_PKG_DIR/*.tgz" "$UNSIGNED/"
		ls -l "$UNSIGNED"
		return
	fi
	_ports=$(cd "$ROOT/ports" && echo */*/Makefile | sed 's,/Makefile,,g')
	# Ask the ports tree for the exact names: the package directory may
	# still hold older versions.
	_files=$(on_host "$_h" "set -e
	    for p in $_ports; do
		cd /usr/ports/mystuff/\$p
		f=\$(make show=PKGFILE)
		test -f \"\$f\" || { echo \"not built: \$p\" >&2; exit 1; }
		echo \"\$f\"
	    done") || die "packages are missing on $_h"
	rm -rf "$UNSIGNED"
	mkdir -p "$UNSIGNED"
	for _f in $_files; do
		copy "$_h:$_f" "$UNSIGNED/"
	done
	ls -l "$UNSIGNED"
}

sign() {
	_h=$(host)
	ls "$UNSIGNED"/*.tgz >/dev/null 2>&1 || die "nothing to sign; run fetch"
	_d=$(on_host "$_h" 'mktemp -d /tmp/omakase-sign.XXXXXXXXXX')
	on_host "$_h" "mkdir $_d/in $_d/out"
	copy "$UNSIGNED"/*.tgz "$_h:$_d/in/"
	# The secret key is readable by root only. doas asks on a terminal,
	# once: the signed packages are given to the user, who removes them.
	on_host -t "$_h" "doas sh -c 'pkg_sign -s signify2 -s $KEY \
	    -o $_d/out -S $_d/in && chown -R \$DOAS_USER $_d/out'"
	rm -rf "$SIGNED"
	mkdir -p "$SIGNED"
	copy "$_h:$_d/out/*.tgz" "$SIGNED/"
	on_host "$_h" "rm -rf $_d"
	ls -l "$SIGNED"
}

# Write $1/index.html linking to the given names. pkg_add(1) finds packages
# by reading these links, and Pages has no directory listings.
index() {
	_dir=$1
	shift
	{
		echo '<!doctype html><meta charset="utf-8"><title>OmakaseBSD packages</title>'
		echo '<h1>OmakaseBSD packages</h1><ul>'
		for _n; do
			echo "<li><a href=\"$_n\">$_n</a></li>"
		done
		echo '</ul>'
	} >"$_dir/index.html"
}

publish() {
	_t=$(mktemp -d)
	trap 'rm -rf "$_t"' EXIT
	_s=$_t/site
	# Start from what is published, to keep the other releases.
	if [ -n "$(git ls-remote --heads "$REMOTE" main)" ]; then
		git clone -q --depth 1 -b main "$REMOTE" "$_s"
		_old=$(git -C "$_s" rev-parse HEAD)
		rm -rf "$_s/.git"
	else
		mkdir "$_s"
		_old=
	fi

	if ls "$SIGNED"/*.tgz >/dev/null 2>&1; then
		rm -rf "${_s:?}/$OPENBSD_VERSION/packages/$ARCH"
		mkdir -p "$_s/$OPENBSD_VERSION/packages/$ARCH"
		cp "$SIGNED"/*.tgz "$_s/$OPENBSD_VERSION/packages/$ARCH/"
	fi

	echo "$DOMAIN" >"$_s/CNAME"
	: >"$_s/.nojekyll"
	for _d in "$_s"/*/packages/*/; do
		[ -d "$_d" ] || continue
		# shellcheck disable=SC2046
		index "${_d%/}" $(cd "$_d" && ls | grep '\.tgz$')
	done
	# shellcheck disable=SC2046
	index "$_s" $(cd "$_s" && ls -d */packages/*/ 2>/dev/null)

	# GitHub's limits: 100 MB a file, about 1 GB a site.
	[ -z "$(find "$_s" -type f -size +99000k)" ] || die "a file is too large"
	[ "$(du -sk "$_s" | cut -f1)" -lt 1000000 ] || die "the site is over 1 GB"

	git -C "$_s" init -q -b main
	git -C "$_s" config user.name omakasebsd-bot
	git -C "$_s" config user.email omakasebsd-bot@users.noreply.github.com
	git -C "$_s" add -A
	git -C "$_s" commit -q --no-gpg-sign -m "Publish packages"
	# Refuse if somebody else published since the clone above.
	git -C "$_s" push -q --force-with-lease="main:$_old" "$REMOTE" HEAD:main
	echo "published to https://$DOMAIN/"
}

case ${1-} in
build)		build;;
fetch)		fetch;;
sign)		sign;;
publish)	publish;;
*)		die "usage: repo.sh [build | fetch | sign | publish]";;
esac
