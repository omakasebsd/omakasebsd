#!/bin/sh
#
# Configure a freshly installed system for the bundled packages. The
# installer runs this in the new system at the end of the install; it is
# packages/setup on the install image.
#
# usage: setup [user [desktop | server]]
#
# Both get our package repository and doas(1) for the user. A server whose
# user has an ssh key allows only keys over ssh. The rest is for a desktop
# only, the default; a server has none of the desktop packages.
#
# A desktop boots into the Omarchy desktop of the user: the first console
# runs Omarchy's autologin in place of getty(8), see ttys(5). The desktop
# comes up locked and asks for the user's password. The other consoles
# keep their login prompt (Ctrl-Alt-F2 and up).
#
# Hyprland reaches the graphics and input devices through seatd(8), which
# only serves members of the group _seatd, and wants a private runtime
# directory.
#
# Firefox needs more memory than the login class of the user allows by
# default, and its unveil(2) sandbox only lets it save to ~/Downloads, which
# has to exist before it starts.

set -u

# Our package repository, in front of OpenBSD's, so that pkg_add(1) finds
# the packages of our own ports and prefers them: it takes a package from
# the first repository in the path that has it. They are signed with the
# key that the image carries next to this script. pkg_add(1) only takes
# the path from the environment, hence /etc/profile, which login shells
# read (root's, and the desktop's, which autologin starts with su -l),
# and doas.conf below. http, because the repository has no certificate
# yet; the signatures are what is checked. OpenBSD's part is
# "installpath", the mirror in /etc/installurl: on a release, pkg_add(1)
# looks for it in packages-stable/ before packages/, and packages-stable/
# is where OpenBSD puts the packages it fixes after the release. Spelling
# the mirror out with %v would leave that out.
PKG_PATH=http://pkg.omakasebsd.org/%v/packages/%a/:installpath
DIR=$(dirname "$0")
for _key in "$DIR"/omakasebsd-*-pkg.pub; do
	[ -f "$_key" ] && install -m 644 -o root -g wheel "$_key" /etc/signify/
done
cat >>/etc/profile <<__EOT

export LC_CTYPE=\${LC_CTYPE:-en_US.UTF-8}

# Packages: OmakaseBSD's repository, then OpenBSD's.
if [ -r /etc/installurl ]; then
	PKG_PATH=$PKG_PATH
	export PKG_PATH
fi
__EOT

if [ -f "$DIR/devvm" ]; then
	install -d -m 755 -o root -g wheel /usr/local/libexec || exit 1
	install -m 755 -o root -g wheel "$DIR/devvm-build" "$DIR/devvm-pf" \
	    "$DIR/devvm-ubuntu" /usr/local/libexec/ || exit 1
	install -m 755 -o root -g wheel "$DIR/devvm" /usr/local/bin/devvm || exit 1
fi

USER=${1-}
KIND=${2:-desktop}

# doas(1) for the members of wheel, which the user is. It asks for the
# password once per session and sets PKG_PATH itself, so that "doas
# pkg_add" finds our packages whatever environment it is called from.
if [ ! -e /etc/doas.conf ]; then
	echo "permit persist setenv { PKG_PATH=$PKG_PATH } :wheel" >/etc/doas.conf
	chmod 600 /etc/doas.conf
fi

# A server whose user got an ssh key in the installer: log in over ssh with
# keys only.
if [ "$KIND" = server ] && [ -n "$USER" ] &&
    [ -s "/home/$USER/.ssh/authorized_keys" ]; then
	cat >>/etc/ssh/sshd_config <<'__EOT'

# OmakaseBSD: the user has an ssh key, so no passwords over ssh.
PasswordAuthentication no
KbdInteractiveAuthentication no
__EOT
fi

[ "$KIND" = desktop ] || exit 0

AUTOLOGIN=/usr/local/libexec/omarchy/autologin

rcctl enable seatd

# Suspend from the desktop: zzz(8) asks apmd(8), which takes the request
# from the members of wheel, as the user is.
rcctl enable apmd

# The system's D-Bus, which the desktop's session bus is not: UPower, whose
# battery the bar shows, is reached on it, and it reads apmd.
rcctl enable messagebus

# Ends the desktop sessions in order at shutdown. rc(8) stops the package
# daemons in the reverse order of pkg_scripts, so it has to come after
# seatd and messagebus, which Hyprland and the session must not lose first.
[ -x /etc/rc.d/omarchy_sessions ] && rcctl enable omarchy_sessions

# The user is in the login class staff, whose soft data size limit is 1536M:
# a browser with a few tabs goes over it and its tabs crash. 4G still keeps
# a runaway process in check.
sed -i '/^staff:/,/:tc=default:/s/:datasize-cur=[^:]*:/:datasize-cur=4096M:/' \
    /etc/login.conf
[ -f /etc/login.conf.db ] && cap_mkdb /etc/login.conf

if [ -n "$USER" ] && id "$USER" >/dev/null 2>&1; then
	# _seatd for the display and input; _shutdown to reboot and power off
	# from the desktop with shutdown(8), without doas.
	usermod -G _seatd,_shutdown "$USER"
	install -d -o "$USER" -g "$(id -gn "$USER")" -m 755 \
	    "/home/$USER/Downloads"
	cat >>"/home/$USER/.profile" <<'__EOT'

# For Wayland: a private runtime directory. The desktop starts by itself
# on the first console; "start-omarchy" starts it by hand on another.
_xdgrun_base=/tmp/run-$(/usr/bin/id -u)
# Reject symlinks and verify ownership/mode 700 if exists, create securely
if [ -e "$_xdgrun_base" ]; then
	if [ -L "$_xdgrun_base" ]; then
		echo "XDG_RUNTIME_DIR: $_xdgrun_base is a symlink, rejecting" >&2
		exit 1
	fi
	[ -d "$_xdgrun_base" ] || { echo "XDG_RUNTIME_DIR: not a directory" >&2; exit 1; }
	[ "$(/usr/bin/stat -f '%Lp' "$_xdgrun_base")" = "700" ] || { echo "XDG_RUNTIME_DIR: wrong mode" >&2; exit 1; }
	_st=$(/usr/bin/stat -f '%u %g' "$_xdgrun_base")
	[ "$_st" = "$(/usr/bin/id -u) $(/usr/bin/id -g)" ] || { echo "XDG_RUNTIME_DIR: wrong ownership" >&2; exit 1; }
else
	/bin/mkdir -m 700 "$_xdgrun_base" || { echo "XDG_RUNTIME_DIR: failed to create" >&2; exit 1; }
fi
export XDG_RUNTIME_DIR="$_xdgrun_base"
__EOT
	if [ -x $AUTOLOGIN ]; then
		sed -i "/^ttyC0[[:space:]]/s|\"/usr/libexec/getty std.9600\"|\"$AUTOLOGIN $USER\"|" \
		    /etc/ttys
	fi
fi
