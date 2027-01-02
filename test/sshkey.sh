#!/bin/ksh
set -eu
export PATH=/bin:/usr/bin
[[ $(id -u) != 0 ]] || exit 1
src=${OMAKASE_WORK:-$PWD/work}/src/distrib/miniroot
scratch=$(mktemp -d "$PWD/sshkey.XXXXXXXX")
trap 'cd /; rm -rf "$scratch"' EXIT
cd "$scratch"
sed -n -e '/^check_sshkey() {$/,/^}$/p' -e '/^ssh_fingerprint() {$/,/^}$/p' \
    -e '/^ask_sshkey() {$/,/^}$/p' "$src/omakase.sh" >fixture
ksh -n fixture
ssh-keygen -q -t ed25519 -N '' -f id
ssh-keygen -q -t ed25519 -N '' -f id2
expected=$(ssh-keygen -lf id.pub | awk '{print $2}')
set +u
. ./fixture
fail() { print -u2 -- "FAIL $*"; exit 1; }
answers=
ask() {
	[[ -n $answers ]] || fail "unexpected question: $1"
	resp=${answers%%\|*}
	if [[ $answers == *'|'* ]]; then
		answers=${answers#*\|}
	else
		answers=
	fi
}
ftp() {
	local out OPTIND=1
	while getopts Vn:o: opt; do
		[[ $opt == o ]] && out=$OPTARG
	done
	shift $((OPTIND-1))
	cp keys "$out"
}
PROFILE=server NETIF=vio0 USERNAME=alice
key=$(cat id.pub)
key2=$(cat id2.pub)
[[ $(ssh_fingerprint "$key") == "${expected#SHA256:}" ]] || fail fingerprint
answers=none
ask_sshkey
[[ -z $SSHKEY ]] || fail none
answers=$key
ask_sshkey
[[ $SSHKEY == "$key" ]] || fail pasted
cp id.pub keys
answers='alice|y'
ask_sshkey
[[ $SSHKEY == "$key" ]] || fail github
answers='alice|n|none'
ask_sshkey
[[ -z $SSHKEY ]] || fail declined
cat id.pub id2.pub >keys
answers='alice|2|y'
ask_sshkey
[[ $SSHKEY == "$key2" ]] || fail multiple
print 'PASS ssh key validation, GitHub fetch and fingerprint confirmation'
