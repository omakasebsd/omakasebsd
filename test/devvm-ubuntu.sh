#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
[ "$(id -u)" != 0 ]
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export HOME=$tmp PATH=$tmp:/bin:/sbin:/usr/bin:/usr/sbin:/usr/local/bin
inputs=$HOME/.devvm/inputs
mkdir -p "$inputs" "$tmp/bin" "$tmp/libexec"
cp site/usr/local/bin/devvm "$tmp/bin/"
cp site/usr/local/libexec/devvm-build site/usr/local/libexec/devvm-ubuntu "$tmp/libexec/"
devvm=$tmp/bin/devvm
cat >"$tmp/libexec/devvm-pf" <<'EOF'
#!/bin/sh
set -eu
[ "$2" = direct ] && [ -f "$HOME/direct" ] || exit 1
case $1 in
check) ;;
start) shift 2; exec "$@";;
*) exit 1;;
esac
EOF
cat >"$tmp/doas" <<'EOF'
#!/bin/sh
set -eu
[ "$1" = vmctl ]
case $2 in
start)
	[ "$3 $4 $5 $6 $7 $8 $9 ${10} ${12}" = '-L -B disk -m 4G -p 2 -r -d' ]
	[ -s "${11}" ] && [ -s "${13}" ] || exit 1
	qemu-img check -f qcow2 "${13}"
	perl -e 'read STDIN, my $header, 104 or die;
	    my ($magic, $version, $size, $order) = unpack "NNx16Q>x64N", $header;
	    die unless $magic == 0x514649fb && $version == 3 && $order == 4;
	    print $size / (1024 ** 3), "G\n"' <"${13}" >"$HOME/size"
	sh -n cd/setup
	sh -n cd/user-data
	grep -q 'virtio_net' cd/network-config
	grep -q '9.9.9.9' cd/network-config
	grep -q 'AuthenticationMethods publickey' cd/setup
	grep -q 'ssh-keygen -A' cd/setup
	grep -q 'cloud-init.disabled' cd/setup
	grep -q 'DEVVM-PROVISIONED' cd/user-data
	grep -Fxq 'systemctl mask --runtime --now serial-getty@ttyS0.service' cd/user-data
	[ -s cd/authorized_keys ] && [ ! -e cd/id_ed25519 ] || exit 1
	cmp cd/crush "$HOME/.devvm/inputs/crush"
	case $(cat "$HOME/size") in
	20G) [ ! -e cd/tools.zip ]; if grep -q sdkmanager cd/setup; then exit 1; fi;;
	64G) cmp cd/tools.zip "$HOME/.devvm/inputs/tools.zip"
		if [ -f "$HOME/.devvm/inputs/licenses/android-sdk-license" ]; then
			cmp cd/android-sdk-license "$HOME/.devvm/inputs/licenses/android-sdk-license"
			grep -Fxq 'test -s android-sdk-license' cd/setup
			if grep -Fq 'yes | sdkmanager' cd/setup; then exit 1; fi
		else
			[ ! -e cd/android-sdk-license ]
			grep -Fxq 'yes | sdkmanager "$@"' cd/setup
		fi
		grep -q 'openjdk-17-jdk-headless' cd/setup
		grep -q 'platforms;android-35' cd/setup;;
	*) exit 1;;
	esac
	echo "${14}" >"$HOME/started";;
console)
	[ "$3" = "$(cat "$HOME/started")" ]
	if [ -e "$HOME/fail" ]; then echo DEVVM-FAILED; exit 0; fi
	if [ -e "$HOME/cloud-error" ]; then echo 'Failed to run module scripts_user'; fi
	echo DEVVM-PROVISIONED
	if [ ! -e "$HOME/interrupted" ]; then echo 'reboot: Power down'; fi;;
status) echo 'ID PID VCPUS MAXMEM CURMEM TTY OWNER STATE NAME'; exit 1;;
stop) [ "$3" = -fw ]; touch "$HOME/stopped";;
*) exit 1;;
esac
EOF
for stub in "$tmp/libexec/devvm-pf" "$tmp/doas"; do
	sh -n "$stub"
	chmod +x "$stub"
done
reject() {
	if "$devvm" build "$@" >"$tmp/log" 2>&1; then exit 1; fi
	[ ! -e "$HOME/.devvm/.lock-build-base" ]
}
reject ubuntu
(
	cd "$inputs"
	qemu-img create -f qcow2 -o compat=0.10 noble.img 8M
	for file in crush tools.zip; do echo "$file" >"$file"; done
	sha256 noble.img crush tools.zip >SHA256
)
reject ubuntu
touch "$HOME/direct"
reject ubuntu-android
echo bad >>"$inputs/crush"
reject ubuntu
grep -q 'unverified Ubuntu inputs' "$tmp/log"
[ ! -e "$HOME/started" ]
echo crush >"$inputs/crush"
touch "$HOME/fail"
reject ubuntu
[ -e "$HOME/stopped" ] && [ ! -e "$HOME/.devvm/ubuntu-base.qcow2" ] || exit 1
rm "$HOME/fail" "$HOME/stopped"
touch "$HOME/interrupted"
reject ubuntu
grep -q 'console closed before' "$tmp/log"
[ -e "$HOME/stopped" ] && [ ! -e "$HOME/.devvm/ubuntu-base.qcow2" ] || exit 1
rm "$HOME/interrupted"
touch "$HOME/cloud-error"
reject ubuntu
grep -q 'cloud-init failed' "$tmp/log"
rm "$HOME/cloud-error"
"$devvm" build ubuntu
[ "$(cat "$HOME/size")" = 20G ]
reject ubuntu
DEVVM_ACCEPT_ANDROID_LICENSES=yes "$devvm" build ubuntu-android
[ "$(cat "$HOME/size")" = 64G ]
mkdir "$inputs/licenses"
echo accepted >"$inputs/licenses/android-sdk-license"
"$devvm" build ubuntu-android "$HOME/accepted.qcow2"
for profile in ubuntu ubuntu-android; do
	base=$HOME/.devvm/$profile-base.qcow2
	[ "$(stat -f %Lp "$base")" = 400 ]
	vmctl create -b "$base" "$HOME/$profile.qcow2"
done
