#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
[ "$(id -u)" != 0 ] || exit 1
export T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
p=$T/helper
sed -e 's|^store=.*|store=$T/store|' \
    -e 's|^installed=.*|installed=$T/installed|' \
    -e 's|^export LC_ALL=C PATH=|export LC_ALL=C PATH=$T:|' \
    -e 's|"0 \$2"|"$(/usr/bin/id -u) $2"|' \
    site/usr/local/libexec/devvm-pf >"$p"
cat >"$T/id" <<'EOF'
#!/bin/sh
echo "${ROOT:-1}"
EOF
cat >"$T/pgrep" <<'EOF'
#!/bin/sh
[ -f "$T/running" ]
EOF
cat >"$T/doas" <<'EOF'
#!/bin/sh
set -eu
case $1 in
"$T/installed")
	[ "$2" = verify ] && [ "$#" = 3 ] || exit 1
	echo "$2 $3" >>"$T/log"
	export ROOT=0
	exec "$@";;
vmctl)
	if ROOT=0 "$T/helper" install direct 2>/dev/null; then exit 1; fi
	touch "$T/start";;
*) exit 1;;
esac
EOF
cat >"$T/pfctl" <<'EOF'
#!/bin/sh
set -eu
case $* in
-si) cat "$T/status";;
-sr) cat "$T/main";;
-ss) cat "$T/states";;
'-v -s Interfaces') cat "$T/interfaces";;
'-a devvm -sr') cat "$T/active";;
'-o none -nvf -') cat;;
'-a devvm -o none -f -') [ "$ROOT" = 0 ]; cat >"$T/active";;
*) exit 1;;
esac
[ "${FAIL:-}" != "$*" ]
EOF
for f in "$p" "$T/id" "$T/pgrep" "$T/doas" "$T/pfctl"; do
	sh -n "$f"
	chmod +x "$f"
done
reject() {
	if "$@" >"$T/out" 2>"$T/err"; then echo "unexpected success: $*" >&2; exit 1; fi
	[ ! -s "$T/out" ]
}
provision() { ROOT=0 "$p" install "$@"; }
main='anchor "devvm" quick on tap all
block drop quick on tap all
pass all'
echo "$main" >"$T/main"
echo 'Status: Enabled for 1 days 00:01:59' >"$T/status"
printf 'all\n  lo0 (skip)\n  tap\ntap0\n' >"$T/interfaces"
touch "$T/states"
echo 'pass all' >"$T/active"
reject "$p" check gateway
reject "$p" install direct
reject provision direct
[ "$(cat "$T/active")" = 'pass all' ]
: >"$T/active"
for bad in 01.2.3.4 1.2.3.256 100.64.1.3 127.0.0.1 1.2.3 example.org '1.2.3.4 pass'; do
	reject provision gateway "$bad" 443
done
for bad in 0 0443 65536 '443 pass'; do reject provision gateway 10.1.1.1 "$bad"; done
reject provision direct extra
provision gateway 10.1.2.3 8443
reject "$p" check gateway
cp "$p" "$T/installed"
chmod 777 "$T/installed"
reject "$p" check gateway
chmod 755 "$T/installed"
reject "$p" verify gateway
reject env ROOT=0 "$T/installed" verify gateway extra
[ "$("$p" check gateway)" = '10.1.2.3 8443' ]
[ "$(cat "$T/log")" = 'verify gateway' ]
grep -Fq 'to 10.1.2.3 port 8443' "$T/active"
[ "$(grep -c '^pass in' "$T/active")" = 1 ]
reject "$p" check direct
reject "$p" start direct doas vmctl start -L
[ ! -e "$T/start" ]
"$p" start gateway doas vmctl start -L
[ -e "$T/start" ]
[ "$(grep -c '^verify gateway$' "$T/log")" = 2 ]
touch "$T/running"
reject provision direct
rm "$T/running"
echo 'tap0 tcp 100.64.1.3:32111 -> 10.1.2.3:8443' >"$T/states"
reject provision direct
: >"$T/states"
chmod 666 "$T/store/policy"
reject "$p" check gateway
chmod 644 "$T/store/policy"
provision direct
"$p" check direct
reject "$p" check gateway
for dest in '(self)' '(self:network)' 100.64.0.0/10 10.0.0.0/8 169.254.0.0/16 192.168.0.0/16; do
	grep -Fxq "block drop in quick inet to $dest" "$T/active"
done
[ "$(grep -c '^pass in' "$T/active")" = 3 ]
[ "$(grep -c 'to 9.9.9.9 port 53 ' "$T/active")" = 2 ]
grep -Fq 'to any port 443 flags S/SA keep state (if-bound)' "$T/active"
[ "$(tail -1 "$T/active")" = 'block drop quick all' ]
for fail in '-si' '-sr' '-v -s Interfaces' '-a devvm -sr' '-o none -nvf -'; do
	reject env FAIL="$fail" "$p" check direct
done
for file in main active interfaces status; do
	mv "$T/$file" "$T/saved"
	: >"$T/$file"
	reject "$p" check direct
	case $file in
	main|active) { echo 'pass quick all'; cat "$T/saved"; } >"$T/$file";;
	interfaces) sed 's/^tap0$/tap0 (skip)/' "$T/saved" >"$T/$file";;
	status) echo 'Status: Disabled' >"$T/$file";;
	esac
	reject "$p" check direct
	if [ "$file" = active ]; then reject provision direct; fi
	mv "$T/saved" "$T/$file"
done
"$p" check direct
echo 'devvm-pf mock tests passed'
