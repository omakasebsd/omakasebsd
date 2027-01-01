#!/bin/sh
set -eu
umask 077
cd "$(dirname "$0")/.."
helper=$PWD/site/usr/local/libexec/devvm-openbsd-updates
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
mkdir "$t/input" "$t/bin"
export PATH=$t/bin:/usr/bin:/bin
cat >"$t/bin/signify" <<'EOF'
#!/bin/sh
set -eu
case $1 in
-Veq) [ "$3" = /etc/signify/openbsd-80-syspatch.pub ] && [ "${FAIL-}" != catalog ] && cp "$5" "$7";;
-Vz) [ "$4" = /etc/signify/openbsd-80-pkg.pub ] && [ "${FAIL-}" != package ];;
*) exit 1;;
esac
EOF
chmod +x "$t/bin/signify"
die() { echo "$*" >&2; exit 1; }
. "$helper"
src=$t/input
patch=syspatch80-001_fixture.tgz
printf 'patch fixture\n' >"$src/$patch"
(cd "$src" && sha256 "$patch") >"$src/SHA256.sig"
printf '001_fixture\n' >"$src/patches"
printf 'fixture-1.0\n' >"$src/packages"
printf 'fixture-0.9\n' >"$src/targets"
printf 'package fixture\n' >"$src/fixture-1.0.tgz"
policy() {
	(cd "$src";
	 printf 'openbsd 8.0 amd64\nexpires %s\n' "$1"
	 shift
	 for f do printf '%s %s\n' "$(sha256 -q "$f")" "$f"; done) >"$src/policy"
}
all="SHA256.sig patches packages targets $patch fixture-1.0.tgz"
future=$(($(date +%s)+3600))
policy "$future" $all
pin=$(sha256 -q "$src/policy")
check() {
	mkdir "$t/$1"
	(cd "$t/$1"; stage_openbsd_updates "$src" "$2")
}
reject() {
	if check "$@" >"$t/error" 2>&1; then die "unexpected acceptance: $1"; fi
	[ ! -e "$t/$1/cd/apply-updates" ]
}
check good "$pin"
sh -n "$t/good/cd/apply-updates"
/usr/bin/ftp -N syspatch -MVo - "file://$t/good/cd/updates/syspatch/8.0/amd64/$patch" |
    cmp "$src/$patch" -
reject unpinned "$(printf '%064d' 0)"
FAIL=catalog reject bad_catalog "$pin"
FAIL=package reject bad_package "$pin"
policy 1 $all
reject expired "$(sha256 -q "$src/policy")"
policy "$future" SHA256.sig patches packages targets fixture-1.0.tgz
reject incomplete "$(sha256 -q "$src/policy")"
policy "$future" $all
pin=$(sha256 -q "$src/policy")
printf 'tampered\n' >>"$src/$patch"
reject bad_digest "$pin"
printf '%s\n' '-all' >"$src/targets"
printf 'patch fixture\n' >"$src/$patch"
policy "$future" $all
reject bad_target "$(sha256 -q "$src/policy")"
printf '%s\n' 'Offline update staging: valid fixture, expiry, bad signatures/digest, incomplete catalog and invalid target PASS'
