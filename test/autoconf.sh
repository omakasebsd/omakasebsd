#!/bin/sh
# Run as a regular user at the repository root with trusted work/src.
set -e
export PATH=/bin:/usr/bin LC_ALL=C
unset CDPATH ENV
umask 077
fail() { echo "FAIL $*" >&2; exit 1; }
[ "$(id -u)" != 0 ] || fail "requires unprivileged user"
src=${OMAKASE_WORK:-$PWD/work}/src/distrib/miniroot
[ -r "$src/omakase.sh" ] && [ -r "$src/install.sub" ] || fail "initialize work/src first"
work=$(mktemp -d "$PWD"/autoconf.XXXXXXXX)
cleanup() {
    cd / && rm -rf "$work" || exit 1
}
trap cleanup 0
trap 'exit 1' HUP INT TERM
cd "$work"

# Keep the real response file writer, answer matching and IPv4 configuration.
# Redirect fixed installer paths into the fixture.
sed -n -e '/^dhcp_probe() {$/,/^}$/p' -e '/^ask_static() {$/,/^}$/p' \
    -e '/^wifi_handover() {$/,/^}$/p' -e '/^setup_network() {$/,/^}$/p' \
    -e '/^write_respfile() {$/,/^}$/p' "$src/omakase.sh" |
    sed -e 's@/tmp/i/layout@./layout@g;s@/etc/resolv.conf@./resolv.conf@g' \
        -e 's@/etc/firmware@./firmware@g;s@/dev/\${MEDIA}b@./media@g' >fixture || fail frontend
sed -n -e '/^_autorespond() {$/,/^}$/p' -e '/^ask_until() {$/,/^}$/p' \
    -e '/^v4_config() {$/,/^}$/p' -e '/^v4_info() {$/,/^}$/p' \
    -e '/^hextodec() {$/,/^}$/p' -e '/^isin() {$/,/^}$/p' "$src/install.sub" |
    sed 's@/tmp/ai/ai.conf@./ai.conf@g' >>fixture || fail backend
sed -n -e '/^install_syspatches() {$/,/^}$/p' -e '/^have_default_route() {$/,/^}$/p' \
    "$src/install.sub" | sed -e 's@/mnt/tmp/@./@g;s@/mnt@./target@g' \
        -e 's@/etc/bsd.re-config@./bsd.re-config@g;s@/tmp/syspatch@./syspatch@g' >>fixture || fail syspatch
sed 's@/dev/null@@g' fixture >paths
if grep -Eq '/(tmp|etc|dev)/' paths; then fail "unexpected installer path"; fi

# Run just the extracted installer functions and their callers in ksh.
cat >>fixture <<'KSH'
fail() { echo "FAIL $*" >&2; exit 1; }
# Simulate a lease on an interface outside the installer's dhcp group.
ifconfig() {
    case "$*" in
    "vio0 inet autoconf") leased=yes ;;
    "vio0"|"vio0 inet")
        echo 'vio0: flags=1<UP>'
        [[ $leased = yes ]] && echo ' inet 192.0.2.42 netmask 0xfffff000' ;;
    "vio0 -inet") leased=no ;;
    "vio0 -group dhcp") : ;;
    "vio0 192.0.2.42 netmask 255.255.240.0") leased=yes ;;
    *) fail "unexpected ifconfig" ;;
    esac
}
get_ifs() { [[ $1 = dhcp ]] || fail group; }
dhcp_request() { [[ $1 = vio0 ]] || fail interface; requested=yes; }
dmesg() { print -r -- "$bootlog"; }
route() { fail "unexpected route"; }
ping() { fail "unexpected ping"; }
sysctl() { :; }
add_hostent() { :; }
err_exit() { fail "unmatched answer"; }
ask() { resp=$2; }
PROFILE=server UNLOCK=ssh DATA=root ROOTDISK=sd1 MEDIA=sd0
PASSWORD=fixture USERNAME=test OMA_HOSTNAME=example OMA_DOMAIN= NETIF=vio0
WIFI_NWID= WIFI_KEY= RESPFILE=answers AI_RESPFILE=./ai.conf AI=true
leased=no requested=no
dhcp_probe vio0 || fail probe
ask_static vio0 autoconf || fail choice
[[ -z $V4ADDR && $leased = yes ]] || fail lease
write_respfile || fail writer
cp answers ai.conf || fail handoff
ask() { _autorespond "$1" "$2" || fail question; }
v4_config vio0 example hostname.vio0 || fail configure
line=$(cat hostname.vio0) || fail result
[[ $line = 'inet autoconf' && $requested = yes ]] || fail "wrote $line, DHCP requested=$requested"

# Compare every network answer, including its order and any duplicates.
check_net() {
    local got
    write_respfile || fail writer
    got=$(sed '1d;/^Password for root account =/,$d' answers) || fail answers
    [[ $got = "$2" ]] || fail "$1"
}
NETIF=iwm0 WIFI_NWID=example
check_net wifi 'Network interface to configure = iwm0
IPv4 address for iwm0 = autoconf
Default IPv4 route = none
Access point = example
Security protocol = O'
WIFI_NWID= NETIF=vio0 V4ADDR=192.0.2.42/20 V4GW=192.0.2.1
V6ADDR=2001:db8::2/64 V6GW=fe80::1%vio0 DNS=192.0.2.53
check_net fixed 'Network interface to configure = vio0
IPv4 address for vio0 = 192.0.2.42/20
Default IPv4 route = 192.0.2.1
IPv6 address for vio0 = 2001:db8::2/64
IPv6 default router = fe80::1%vio0
DNS nameservers = 192.0.2.53'
V4ADDR= NETIF=
check_net offline 'Network interface to configure = done
Default IPv4 route = none'
PROFILE=desktop NETIF=vio0
bootlog='real mem = 2130681856 (2031MB)'
check_net desktop 'Network interface to configure = vio0
Default IPv4 route = none'
grep -Eq '^swap[[:space:]]+80M-2287M[[:space:]]' layout || fail swap
grep -Eq '^/var[[:space:]]+80M-8158M[[:space:]]' layout || fail var
bootlog=
write_respfile || fail 'missing memory report'
grep -Eq '^swap[[:space:]]+80M-4352M[[:space:]]' layout || fail 'swap fallback'
get_ifs() { echo iwn0; }
is_wifi() { return 0; }
mount() { :; }
umount() { :; }
ask_wifi() { WIFI_NWID=example WIFI_KEY=fixturekey; }
ifconfig() { echo 'status: active'; }
sleep() { :; }
unconfigure() { :; }
ask() { [[ $1 = 'IPv4 address for iwn0?'* ]] || fail prompt; resp=none; }
FWDEV=firmware.dev
setup_network
[[ $resp = none && ! -e $FWDEV && -z $WIFI_KEY ]] || fail teardown
check_net timeout 'Network interface to configure = done
Default IPv4 route = none'
MODE=install ARCH=amd64 http_proxy=
mkdir -p target/usr/sbin target/usr/share/relink/kernel/GENERIC || fail target
cp /usr/sbin/syspatch target/usr/sbin/syspatch || fail syspatch
route() { [[ $3 = "$family" ]]; }
chroot() {
    ksh -n ./syspatch || fail syntax
    grep -q 'pgrep ' ./syspatch && fail 'ramdisk process lookup'
    [[ $(grep -c 'timeout -k 5 60 ftp -N syspatch' ./syspatch) = 3 ]] || fail downloads
    grep -q 'signify -Veq' ./syspatch || fail verification
    touch attempted
    return ${patch_status:-0}
}
sha256() { echo fixture; }
family=
install_syspatches GENERIC || fail offline
[[ ! -e attempted ]] || fail 'offline syspatch'
for family in -inet -inet6 proxy; do
    [[ $family = proxy ]] && http_proxy=fixture
    install_syspatches GENERIC
    [[ -e attempted ]] || fail "$family syspatch"
    rm attempted
done
patch_status=124
install_syspatches GENERIC >result || fail 'download timeout stopped install'
grep -q 'Run syspatch after boot' result || fail 'missing retry instructions'
[[ ! -e syspatch && ! -e syspatch-relink ]] || fail cleanup
cmp /usr/sbin/syspatch target/usr/sbin/syspatch || fail 'changed installed syspatch'
KSH
awk '/if \[\[ \$MODE == install && \$AI == true && -n \$PKGDEV / { emit=1 }
    emit { print; if (prev == "__EOT" && $0 == "\tfi") exit; prev=$0 }' \
    "$src/install.sub" | sed 's@/mnt/etc/rc.firsttime@./firsttime@g' >generate
if grep -q '/mnt/' generate; then fail 'unexpected target path'; fi
[ -s generate ] || fail 'missing first boot patch step'
cat >>fixture <<'KSH'
_syspatch_archs=amd64 PKGDEV=/dev/sd0a AI=true OMA_KEY_MEDIA=sd0
. ./generate
ksh -n firsttime || fail 'first boot syntax'
syspatch() {
    [[ $# = 0 ]] || fail 'only checked for patches'
    ((calls++))
    if [[ $patch_status = update && $calls = 1 ]]; then
        version=new
        return 2
    fi
    [[ $patch_status = update ]] && return 0
    return $patch_status
}
sha256() { echo "$version"; }
http_proxy= family= calls=0 version=old
. ./firsttime >result
[[ $calls = 0 ]] || fail 'offline first boot'
family=-inet
for patch_status in 0 1 2 update; do
    calls=0
    . ./firsttime >result
    case $patch_status in
    update) [[ $calls = 2 ]] || fail 'self-update retry';;
    *) [[ $calls = 1 ]] || fail 'first boot attempt';;
    esac
    case $patch_status in
    0|update) grep -q 'Reboot' result || fail 'reboot notice';;
    1) grep -q 'Run syspatch' result || fail 'failure notice';;
    2) grep -q 'No outstanding' result || fail 'already current';;
    esac
done
AI=false
rm firsttime
. ./generate
grep -q 'syspatch -c' firsttime || fail 'interactive check'
echo 'PASS autoconf handoff, wifi, dual stack, offline, desktop and syspatch'
KSH
/bin/ksh -n fixture
/bin/ksh fixture
