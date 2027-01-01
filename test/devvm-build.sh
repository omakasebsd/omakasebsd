#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
builder=$PWD/site/usr/local/libexec/devvm-build
sh -n "$builder"
[ "$(id -u)" != 0 ]
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
export HOME=$t PATH=$t:/bin:/sbin:/usr/bin:/usr/sbin
export trust=$PWD/signify/omakasebsd-80-pkg.pub
cat >"$t/ftp" <<'EOF'
#!/bin/sh
set -eu
[ "$1 $2" = '-V -o' ]
case $4 in
https://raw.githubusercontent.com/omakasebsd/pkg/main/8.0/packages/amd64/crush-1.2.1.tgz) ;;
https://cdn.openbsd.org/pub/OpenBSD/8.0/amd64/*|https://cdn.openbsd.org/pub/OpenBSD/8.0/packages/amd64/*) ;;
*) exit 1;;
esac
printf '%s\n' "$4" >"$3"
EOF
cat >"$t/signify" <<'EOF'
#!/bin/sh
set -eu
case $1 in
-Veq) cp "$5" "$7";;
-C) [ "$3 $5" = '/etc/signify/openbsd-80-base.pub SHA256.sig' ]
	case " $* " in *' INSTALL.amd64 '*) ;; *) exit 1;; esac
	[ "${fail-}" != release ];;
-Vz)
	case $6 in
	*/crush-*) cmp "$4" "$trust";;
	*/libtest-*) [ "${fail-}" != package ];;
	*) [ "$4" = /etc/signify/openbsd-80-pkg.pub ];;
	esac
	touch "$6.checked";;
*) exit 1;;
esac
EOF
cat >"$t/pkg_info" <<'EOF'
#!/bin/sh
set -eu
[ -f "$2.checked" ]
name=${2##*/}
echo "@name ${name%.tgz}"
case $name in git-*) echo '@depend devel/libtest:libtest-*:libtest-1.0';; esac
EOF
cat >"$t/doas" <<'EOF'
#!/bin/sh
set -eu
[ "$1" = vmctl ]
case $2 in
start)
	if [ "$3" = -B ]; then
		if [ "$#" = 9 ]; then
			[ "$3 $4 $5 $6 $7" = '-B disk -m 2G -d' ] && [ -s "$8" ]
			echo "$9" >"$HOME/started"
			printf '%s\n' verify >"$HOME/phase"
		else
			[ "$#" = 11 ] && [ "$3 $4 $5 $6 $7 $9" = '-B disk -m 4G -r -d' ]
			[ -s "$8" ] && [ -s "${10}" ] && [ ! -e cd/setup ]
			sh -n cd/apply-updates
			echo "${11}" >"$HOME/started"
			printf '%s\n' updated >"$HOME/phase"
		fi
		exit 0
	fi
	[ "$#" = 11 ] && [ "$3 $4 $5 $7 $9" = '-m 2G -b -r -d' ] || exit 1
	[ -s "$6" ] && [ -s "$8" ] && [ -s "${10}" ] || exit 1
	sh -n cd/build
	sh -n cd/setup
	[ -s cd/8.0/amd64/INSTALL.amd64 ]
	[ -s cd/packages/libtest-1.0.tgz ]
	[ ! -e cd/id_ed25519 ]
	awk 'NF != 2 || $1 != "ssh-ed25519" {exit 1}' cd/authorized_keys
	grep -Fq 'interface vio0 { ignore dns }' cd/setup
	grep -Fq 'nameserver 9.9.9.9' cd/setup
	grep -Fq 'ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub >/dev/console' cd/setup
	grep -Fq 'useradd -m -g =uid -s /bin/ksh' cd/setup
	grep -Fq 'PasswordAuthentication no' cd/setup
	echo "${11}" >"$HOME/started";;
console)
	[ "$3" = "$(cat "$HOME/started")" ]
	if [ -e "$HOME/phase" ]; then
		printf 'boot> '
		perl -e 'local $/="\r"; <STDIN> eq "boot -s\r" or exit 1'
		printf 'Enter pathname of shell: '
		perl -e 'local $/="\r"; <STDIN> eq "\r" or exit 1'
		printf '# '
		if [ "$(cat "$HOME/phase")" = verify ]; then
			perl -e 'local $/="\r"; <STDIN> =~ /sha256 -C \/var\/db\/kernel\.SHA256 \/bsd.*halt -p/ or exit 1'
			[ "${fail-}" != verify ] || { echo DEVVM-FAILED; exit 1; }
			printf '%s\n' DEVVM-UPDATE-COMPLETE 'syncing disks... done'
			exit 0
		fi
		perl -e 'local $/="\r"; <STDIN> =~ /sh -e \/mnt\/apply-updates.*halt -p/ or exit 1'
		[ "${fail-}" != update ] || { echo DEVVM-FAILED; exit 1; }
		printf '%s\n' DEVVM-UPDATES-APPLIED DEVVM-UPDATE-COMPLETE 'syncing disks... done'
		exit 0
	fi
	printf '(A)utoinstall or (S)hell? '
	[ "$(dd bs=1 count=2 2>/dev/null)" = "$(printf 's\r')" ]
	printf '\n# '
	perl -e 'local $/="\r"; <STDIN> =~ /sh \/tmp\/build.*halt -p/ or exit 1'
	[ "${fail-}" != console ] || exit 1
	echo DEVVM-PROVISIONED
	echo 'syncing disks... done';;
status) echo '  ID PID VCPUS MAXMEM CURMEM TTY OWNER STATE NAME'; exit 1;;
stop) [ "$3" = -fw ]; touch "$HOME/stopped";;
*) exit 1;;
esac
EOF
for stub in ftp signify pkg_info doas; do
	sh -n "$t/$stub"
	chmod +x "$t/$stub"
done
reject() {
	if "$builder" "$@" >"$t/out" 2>&1; then echo 'unexpected success' >&2; exit 1; fi
	[ ! -e "$t/.devvm/.lock-build-base" ]
}
base=$t/.devvm/openbsd-base.qcow2
key=$t/.devvm/id_ed25519
reject a b
reject openbsd --require-security-updates
grep -Fq 'security update inputs unavailable' "$t/out"
reject openbsd --generation missing --require-security-updates
grep -Fq 'security update inputs unavailable' "$t/out"
reject openbsd --generation ../escape
reject ubuntu --generation release
[ ! -e "$t/.devvm" ] && [ ! -e "$t/started" ]
fail=release reject
[ -s "$key" ] && [ -s "$key.pub" ]
rm "$key.pub"
fail=package reject
[ -s "$key.pub" ] && [ ! -e "$t/started" ]
echo 'extra key' >>"$key.pub"
reject
ssh-keygen -y -f "$key" >"$key.pub"
fail=console reject
[ -e "$t/stopped" ] && [ ! -e "$base" ]
"$builder"
[ "$(stat -f %Lp "$base")" = 400 ]
reject
vmctl create -b "$base" "$t/overlay.qcow2"
"$builder" "$t/custom base.qcow2"
[ -s "$t/custom base.qcow2" ]
old=$(sha256 -q "$base")
"$builder" openbsd --generation release_1 >"$t/out"
grep -Fq 'Security update status: unavailable' "$t/out"
generation=$t/.devvm/openbsd-base-release_1.qcow2
[ "$(stat -f %Lp "$generation")" = 400 ]
reject openbsd --generation release_1
[ "$(sha256 -q "$base")" = "$old" ] && [ -f "$t/overlay.qcow2" ]
inputs=$t/.devvm/inputs/openbsd-updates
mkdir -p "$inputs"
: >"$inputs/SHA256.sig"
printf '%s\n' fixture-1.0 >"$inputs/packages"
printf '%s\n' fixture-0.9 >"$inputs/targets"
printf '%s\n' 001_fixture >"$inputs/patches"
printf 'patch fixture\n' >"$inputs/syspatch80-001_fixture.tgz"
(cd "$inputs" && sha256 syspatch80-001_fixture.tgz) >"$inputs/SHA256.sig"
(cd "$inputs"; printf 'openbsd 8.0 amd64\nexpires %s\n' "$(($(date +%s)+3600))"; for f in SHA256.sig packages targets patches syspatch80-001_fixture.tgz; do printf '%s %s\n' "$(sha256 -q "$f")" "$f"; done) >"$inputs/policy"
DEVVM_UPDATE_POLICY_SHA256=$(sha256 -q "$inputs/policy")
DEVVM_UPDATE_PREDECESSOR=$t/update-fixture.qcow2
vmctl create -s 1M "$DEVVM_UPDATE_PREDECESSOR"
chmod 400 "$DEVVM_UPDATE_PREDECESSOR"
old_fixture=$(sha256 -q "$DEVVM_UPDATE_PREDECESSOR")
export DEVVM_UPDATE_POLICY_SHA256 DEVVM_UPDATE_PREDECESSOR
reject_failed=$t/.devvm/openbsd-base-failed_update.qcow2
fail=update reject openbsd --generation failed_update --require-security-updates
[ ! -e "$reject_failed" ] && [ "$(sha256 -q "$base")" = "$old" ]
fail=verify reject openbsd --generation failed_boot --require-security-updates
[ ! -e "$t/.devvm/openbsd-base-failed_boot.qcow2" ]
"$builder" openbsd --generation updated --require-security-updates >"$t/out"
grep -Fq 'Security update status: applied reviewed snapshot' "$t/out"
[ "$(stat -f %Lp "$t/.devvm/openbsd-base-updated.qcow2")" = 400 ]
[ "$(sha256 -q "$DEVVM_UPDATE_PREDECESSOR")" = "$old_fixture" ]
[ "$(sha256 -q "$base")" = "$old" ]
set -- "$t/.devvm"/.devvm-build.*
[ ! -e "$1" ]
