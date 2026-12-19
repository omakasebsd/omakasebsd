#!/bin/sh
#
# What the Try OmakaseBSD VM needs beyond an OmakaseBSD desktop install.
# build/mktryimage.sh runs it in the new system after the installer's
# packages/setup (build/pkg-setup.sh), as packages/try-setup.
#
# usage: try-setup user

set -u

USER=${1-}
DIR=$(dirname "$0")

# The VM's console is its display; its serial port goes to a log file.
echo 'set tty fb0' >/etc/boot.conf

# Mesa has no driver of its own for bochsdrm(4), the VM's display. Name
# kms_swrast, which renders with llvmpipe into the display's dumb
# buffers; without it Hyprland finds no usable GPU and stops.
cat >>/etc/profile <<'__EOT'

# The Try OmakaseBSD VM: Mesa renders in software (llvmpipe) for the
# display, which has no driver of its own in Mesa.
MESA_LOADER_DRIVER_OVERRIDE=kms_swrast
export MESA_LOADER_DRIVER_OVERRIDE
__EOT

# Grow / to the end of a larger disk at boot, see mount_growfs. Its line
# goes first: rc(8) mounts what fstab lists in order, and the line for /
# already makes / read-write.
install -m 555 -o root -g bin "$DIR/mount_growfs" /sbin/mount_growfs
install -m 555 -o root -g bin "$DIR/try-growfs" /usr/local/libexec/try-growfs
{ echo 'root /dev growfs rw 0 0'; cat /etc/fstab; } >/etc/fstab.new
mv /etc/fstab.new /etc/fstab
chmod 644 /etc/fstab

# The desktop follows the size of the app's window: follow-display
# switches Hyprland to the display's new preferred mode when bochsdrm(4)
# reports one.
install -m 555 -o root -g bin "$DIR/try-displaywatch" \
    /usr/local/libexec/try-displaywatch
install -m 555 -o root -g bin "$DIR/try-follow-display" \
    /usr/local/libexec/try-follow-display
install -m 555 -o root -g wheel "$DIR/try_display" /etc/rc.d/try_display
rcctl enable try_display

# The Try kernel stays /bsd through OpenBSD's updates: reorder_kernel(8)
# and syspatch(8) link it from its own objects (build/mktryimage.sh), and
# kernel-check, run before reorder_kernel at every boot, puts it back if
# something else replaced it.
install -m 555 -o root -g bin "$DIR/try-kernel-check" \
    /usr/local/libexec/try-kernel-check
echo '/usr/local/libexec/try-kernel-check' >>/etc/rc.local

# The user, password, host name, keyboard and time zone from the app's
# first-run form, once, from the seed disk the app attaches to a new VM
# (firstboot). rc.local runs before init(8) starts the autologin.
install -m 555 -o root -g bin "$DIR/try-firstboot" \
    /usr/local/libexec/try-firstboot
echo '/usr/local/libexec/try-firstboot' >>/etc/rc.local

# The clipboard shared with the Mac (clipboard.c) goes over a second
# network interface that reaches only the app: a QEMU user network of its
# own, which hands a connection to 10.254.254.100 port 7277 to the app.
# The file named by the interface's address (netstart(8)) wins over
# hostname.vio0, which the interface may be: a fixed address, no DHCP,
# no route beyond its own network.
install -m 555 -o root -g bin "$DIR/try-clipboard" \
    /usr/local/libexec/try-clipboard
install -m 555 -o root -g bin "$DIR/try-clipboard-start" \
    /usr/local/libexec/try-clipboard-start
echo 'inet 10.254.254.15 255.255.255.0' >/etc/hostname.52:54:00:0c:1b:0a
chmod 640 /etc/hostname.52:54:00:0c:1b:0a

# Updates are omakase-update's, a package Omarchy depends on: syspatch(8),
# then packages. PKG_PATH, which pkg-setup.sh set for the shells and for
# doas(1), names the image's first-use packages and OpenBSD's mirror;
# omakase-update looks for ours by itself.
sed -i 's|http://pkg.omakasebsd.org/%v/packages/%a/:installpath|/usr/local/share/try-packages/:installpath|' \
    /etc/profile /etc/doas.conf

# The packages the desktop installs on first use of a feature, signed
# with the image's own key (build/try-image.sh, README.md "First use").
install -d -m 755 -o root -g wheel /usr/local/share/try-packages
install -m 644 -o root -g wheel "$DIR"/firstuse/*.tgz \
    /usr/local/share/try-packages/
install -m 644 -o root -g wheel "$DIR"/omakasebsd-try-*-pkg.pub /etc/signify/

# No password for root: the user has doas(1).
usermod -p '*' root

# The user logs in on the first console without a prompt (pkg-setup.sh
# set that up); the desktop starts locked. The password is the user's.
# On arm64 ttyC0 is off in ttys(5): the console is the serial port, or,
# with "set tty fb0", ttyC0 itself, which the "console" line serves. Here
# the console is the display, so ttyC0 runs the autologin and the console
# line no getty, which would compete with it for the same terminal.
sed -i -e '/^ttyC0[[:space:]]/s/[[:space:]]off[[:space:]]/ on /' \
    -e '/^console[[:space:]]/s/[[:space:]]on[[:space:]]/ off /' /etc/ttys
[ -n "$USER" ] || exit 0
grep -q "^ttyC0.*autologin $USER" /etc/ttys ||
	echo "try-setup: no autologin for $USER on ttyC0" >&2

# Only the desktop's user may reach the app's clipboard, by user ID,
# which stays when the first-run form renames the user (firstboot).
cat >>/etc/pf.conf <<__EOT

# The clipboard shared with the Mac (Try OmakaseBSD): only the desktop's
# user reaches the app; nothing else on that network.
pass out quick proto tcp to 10.254.254.100 port 7277 user $(id -u "$USER")
block return out quick to 10.254.254.0/24
__EOT

# The guest never turns its display off (see display-on.lua), keeps its
# size when Hyprland's configuration is loaded again (display-size.lua), and starts
# the clipboard's daemon with the desktop (clipboard.lua). Omarchy's
# Hyprland configuration loads the files in the user's toggles folder.
_home=$(getent passwd "$USER" | cut -d: -f6)
_group=$(id -gn "$USER")
if [ -d "$_home" ]; then
	for _d in .local .local/state .local/state/omarchy \
	    .local/state/omarchy/toggles .local/state/omarchy/toggles/hypr; do
		install -d -o "$USER" -g "$_group" -m 755 "$_home/$_d"
	done
	install -m 644 -o "$USER" -g "$_group" "$DIR/try-display-on.lua" \
	    "$_home/.local/state/omarchy/toggles/hypr/try-display-on.lua"
	install -m 644 -o "$USER" -g "$_group" "$DIR/try-display-size.lua" \
	    "$_home/.local/state/omarchy/toggles/hypr/try-display-size.lua"
	install -m 644 -o "$USER" -g "$_group" "$DIR/try-clipboard.lua" \
	    "$_home/.local/state/omarchy/toggles/hypr/try-clipboard.lua"
else
	echo "try-setup: no home for $USER" >&2
fi
