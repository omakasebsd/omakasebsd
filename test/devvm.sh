#!/bin/sh

set -eu
cd "$(dirname "$0")/.."
devvm=$PWD/site/usr/local/bin/devvm
sandbox=$(mktemp -d)
trap 'rm -rf "$sandbox"' EXIT
export HOME=$sandbox PATH=$sandbox:$PATH
mkdir "$HOME/.devvm" "$HOME/guest"
touch "$HOME/.devvm/id_ed25519"
cat >"$HOME/doas" <<'EOF'
#!/bin/sh
set -eu
[ "$1" = vmctl ]
case $2 in
status) [ ! -e "$HOME/down" ] || exit 1; cat "$HOME/status";;
start) [ "$3" = -L ] && [ -f "$7" ] || exit 1; echo "7 123 running $8" >"$HOME/status";;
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
*'exec crush') test -d project/.git;;
*) /bin/sh -c "$2";;
esac
EOF
chmod +x "$HOME/doas" "$HOME/ssh"
touch "$HOME/status"
vmctl create -s 8M "$HOME/base.qcow2"
reject() {
	if "$devvm" "$@"; then echo "unexpected success: $*" >&2; exit 1; fi
}
reject create ../bad
"$devvm" create demo "$HOME/base.qcow2"
reject create demo "$HOME/base.qcow2"
reject destroy demo
"$devvm" start demo
reject reset demo --discard
reject destroy demo --discard
"$devvm" crush demo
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
