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
https://raw.githubusercontent.com/omakasebsd/pkg/main/8.0/packages/amd64/crush-1.1.0.tgz) ;;
https://cdn.openbsd.org/pub/OpenBSD/8.0/amd64/*|https://cdn.openbsd.org/pub/OpenBSD/8.0/packages/amd64/*) ;;
*) exit 1;;
esac
printf '%s\n' "$4" >"$3"
EOF
cat >"$t/signify" <<'EOF'
#!/bin/sh
set -eu
case $1 in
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
set -- "$t/.devvm"/.devvm-build.*
[ ! -e "$1" ]
