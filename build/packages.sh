#!/bin/sh
#
# Collect the packages that are bundled on the install image, in
# work/packages/<arch>/: those named by BUNDLED_PACKAGES_DESKTOP and
# BUNDLED_PACKAGES_SERVER in upstream.conf and everything they depend on.
#
# usage: packages.sh
#
# Runs on an OmakaseBSD machine, as a normal user. Packages of our own ports
# must already be in work/packages/<arch>/ours/; scripts/ports.sh puts them
# there. The others are fetched from the OpenBSD mirror by pkg_add(1), which
# checks their signatures and resolves the dependencies. Nothing is
# installed: pkg_add runs with -n, which still copies every package it
# fetches to PKG_CACHE, and with an empty package database, so that it
# fetches every dependency, also those this machine has installed. The
# cache is what we keep, in work/packages/<arch>/deps/.

ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/scripts/lib.sh"

P=$WORK/packages/$OPENBSD_ARCH

need_native
ls "$P"/ours/*.tgz >/dev/null 2>&1 || die "no packages in $P/ours"

DB=$(mktemp -d /tmp/omakase-pkgdb.XXXXXXXXXX)
trap 'rm -rf "$DB" "$P/deps.tmp"' EXIT

rm -rf "$P/deps.tmp"
mkdir "$P/deps.tmp"
# shellcheck disable=SC2086
PKG_DBDIR=$DB PKG_CACHE=$P/deps.tmp \
PKG_PATH=$P/ours/:$(cat /etc/installurl)/$OPENBSD_VERSION/packages/$OPENBSD_ARCH/ \
    pkg_add -n -D unsigned -I -x $(printf '%s\n' $BUNDLED_PACKAGES_DESKTOP \
    $BUNDLED_PACKAGES_SERVER | sort -u)

ls "$P"/deps.tmp/*.tgz >/dev/null 2>&1 ||
	die "pkg_add fetched no packages into $P/deps.tmp"
rm -rf "$P/deps"
mv "$P/deps.tmp" "$P/deps"
echo "$(ls "$P/deps" | wc -l | tr -d ' ') packages in $P/deps"
