#!/usr/local/bin/bash
# Lay out a theme's preview in a running OmakaseBSD desktop: set the theme,
# then open the logo and a listing, btop, and the colours with a git log
# and a calendar, each floating in its place. The pictures in
# ports/wayland/omarchy/files/previews are screens of a 1920x1200 desktop
# staged with this, one per theme:
#
#	for t in $(ls /usr/local/share/omarchy/themes); do
#		stage.sh "$t"; <take the screen as $t.png>
#	done
#
# and made smaller with
#
#	magick $t.png -dither None -colors 256 \
#	    -define png:compression-level=9 PNG8:$t.png
#
# The Try VM has no grim; its screens were taken from outside, with QEMU's
# screendump. The commits listed are made up. It needs bash, foot and
# btop.
set -u
t=$1
export LANG=en_US.UTF-8 LC_ALL=en_US.UTF-8
pkill -f 'app-id=preview-' 2>/dev/null
omarchy-theme-set "$t" >/dev/null 2>&1
sleep 2
hyprctl eval '
hl.window_rule({ name = "pv-a", match = { class = "^preview-a$" }, float = true, size = "710 500", move = "110 100" })
hl.window_rule({ name = "pv-c", match = { class = "^preview-c$" }, float = true, size = "710 480", move = "110 620" })
hl.window_rule({ name = "pv-b", match = { class = "^preview-b$" }, float = true, size = "710 1000", move = "1100 100" })
hl.config({ cursor = { invisible = true } })' >/dev/null
a=$(mktemp) c=$(mktemp)
cat >"$a" <<'A'
omarchy-show-logo
printf '  \e[1m%s\e[0m  %s\n\n' "$(uname -sr)" "$(uname -m)"
cd "$OMARCHY_PATH" && ls --color=always -F | head -12 | column -c 100
A
cat >"$c" <<'C'
printf '\n'
for row in 4 10; do printf '  '; for i in 0 1 2 3 4 5 6 7; do printf '\e[%d%dm      \e[0m' $row $i; done; printf '\n'; done
printf '\n'
printf '  \e[33m~/src/omakasebsd\e[0m on \e[35m main\e[0m \e[32m✓\e[0m\n  \e[34m❯\e[0m git log --oneline -6\n'
printf '  \e[33m%s\e[0m %s\n' 99fd7e6 "Keep the display on when idle" 1eef7c1 "Follow the size of the window" 0d598b8 "Follow a display size change" e1b648b "Grow the root filesystem" d75e5b0 "Clear the screen on takeover" 3a1c2f0 "Offer an encrypted mirror"
printf '\n  '; cal | sed '1!s/^/  /'
C
# foot now and then aborts as it starts; open again what is missing.
open_window() {
	case $1 in
	a) setsid foot --app-id=preview-a bash -c ". $a; exec sleep 1d" ;;
	b) setsid foot --app-id=preview-b btop ;;
	c) setsid foot --app-id=preview-c bash -c ". $c; exec sleep 1d" ;;
	esac >/dev/null 2>&1 &
}
for try in 1 2 3; do
	for w in a b c; do
		pgrep -f "app-id=preview-$w" >/dev/null || open_window $w
		sleep 0.5
	done
	sleep 3
done
sleep 2
rm -f "$a" "$c"
