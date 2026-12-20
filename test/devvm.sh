#!/bin/sh

set -eu
cd "$(dirname "$0")/.."
sandbox=$(mktemp -d)
trap 'rm -rf "$sandbox"' EXIT
export HOME=$sandbox PATH=$sandbox:$PATH
mkdir "$HOME/.devvm" "$HOME/guest" "$HOME/bin" "$HOME/libexec"
devvm=$HOME/bin/devvm
cp site/usr/local/bin/devvm "$devvm"
cat >"$HOME/libexec/devvm-pf" <<'EOF'
#!/bin/sh
[ "$2" = "$(cat "$HOME/policy")" ] || exit 1
case $1 in
check) echo '192.0.2.10 8443';;
start) shift 2; exec "$@";;
*) exit 1;;
esac
EOF
chmod +x "$HOME/libexec/devvm-pf"
touch "$HOME/.devvm/id_ed25519"
cat >"$HOME/vmctl" <<'EOF'
#!/bin/sh
set -eu
case $1 in
create) exec /usr/sbin/vmctl "$@";;
status)
	[ ! -e "$HOME/down" ] || exit 1
	echo '  ID   PID VCPUS MAXMEM CURMEM TTY OWNER STATE NAME'
	[ -s "$HOME/status" ] || exit 1
	cat "$HOME/status";;
*) exit 1;;
esac
EOF
chmod +x "$HOME/vmctl"
cat >"$HOME/doas" <<'EOF'
#!/bin/sh
set -eu
[ "$1" = vmctl ]
case $2 in
start)
	[ "$3 $4 $6 $8" = '-L -m -d -p' ] && [ -f "$7" ] || exit 1
	echo "$5 $9" >"$HOME/resources"
	echo "7 123 running ${10}" >"$HOME/status";;
stop) [ "$3" = -w ] || exit 1; : >"$HOME/status";;
*) exit 1;;
esac
EOF
cat >"$HOME/ssh" <<'EOF'
#!/bin/sh
set -eu
cd "$HOME/guest"
while [ $# -gt 2 ]; do shift; done
[ "$1" = dev@100.64.7.3 ] || exit 1
case $2 in
'sudo -n /usr/bin/systemctl poweroff') : >"$HOME/status";;
*'exec crush --normal')
	test -d project/.git
	printf '%s\n' https://127.0.0.1 example temporary | /bin/sh -c "$2";;
*) /bin/sh -c "$2";;
esac
EOF
cat >"$HOME/crush" <<'EOF'
#!/bin/sh
set -eu
[ "$1" = --normal ]
if [ -n "${DEVVM_TOKEN-}" ]; then
	[ "$DEVVM_TOKEN" = temporary ]
	[ "$DEVVM_MODEL" = example ]
	config=$CRUSH_GLOBAL_CONFIG/crushrc
	grep -Fq '$DEVVM_TOKEN' "$config"
	if grep -q temporary "$config"; then exit 1; fi
	echo gateway >"$HOME/launch"
else
	echo direct >"$HOME/launch"
fi
EOF
printf '#!/bin/sh\nexit 0\n' >"$HOME/stty"
chmod +x "$HOME/doas" "$HOME/ssh" "$HOME/crush" "$HOME/stty"
touch "$HOME/status"
vmctl create -s 8M "$HOME/base.qcow2"
reject() {
	if "$devvm" "$@"; then echo "unexpected success: $*" >&2; exit 1; fi
}
reject create ../bad
cp "$HOME/base.qcow2" "$HOME/.devvm/openbsd-base.qcow2"
"$devvm" create demo
reject create demo "$HOME/base.qcow2"
reject destroy demo
echo unconfigured >"$HOME/policy"
reject start demo
test ! -s "$HOME/status"
test ! -e "$HOME/.devvm/demo/mode"
echo direct >"$HOME/policy"
reject start demo
"$devvm" start demo --direct
"$devvm" crush demo
test "$(cat "$HOME/launch")" = direct
"$devvm" stop demo
echo gateway >"$HOME/policy"
reject start demo --direct
reject start demo
"$devvm" reset demo --discard
"$devvm" start demo
reject reset demo --discard
reject destroy demo --discard
"$devvm" crush demo
test "$(cat "$HOME/launch")" = gateway
test "$(git rev-list --count HEAD)" = "$(git -C "$HOME/guest/project" rev-list --count HEAD)"
printf 'new file\n' >"$HOME/guest/project/devvm-fixture"
"$devvm" crush demo
"$devvm" diff demo | grep devvm-fixture
"$devvm" export demo >"$HOME/changes.patch"
git apply --check "$HOME/changes.patch"
test -z "$(git -C "$HOME/guest/project" diff --cached --name-only)"
"$devvm" stop demo
touch "$HOME/down"
reject destroy demo --discard
rm "$HOME/down"
"$devvm" reset demo --discard
"$devvm" destroy demo --discard
test ! -e "$HOME/.devvm/demo"
test -f "$HOME/base.qcow2"
test "$(cat "$HOME/resources")" = '2G 1'
for profile in ubuntu ubuntu-android; do
	cp "$HOME/base.qcow2" "$HOME/.devvm/$profile-base.qcow2"
	"$devvm" create linux "$profile"
	test "$(cat "$HOME/.devvm/linux/base")" = "$HOME/.devvm/$profile-base.qcow2"
	"$devvm" reset linux --discard
	"$devvm" start linux
	case $profile in ubuntu) expected='2G 2';; *) expected='8G 4';; esac
	test "$(cat "$HOME/resources")" = "$expected"
	"$devvm" stop linux
	"$devvm" destroy linux --discard
done
"$devvm" create custom ubuntu "$HOME/base.qcow2"
DEVVM_CPUS=3 DEVVM_MEMORY=6G "$devvm" start custom
test "$(cat "$HOME/resources")" = '6G 3'
"$devvm" stop custom
"$devvm" destroy custom --discard
