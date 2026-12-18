---
name: omakasebsd-admin
description: >
  Administer an OmakaseBSD machine (OpenBSD 8.0 with the Omarchy desktop): find, install, update
  and remove packages; services; network, Wi-Fi and DNS; sound; keyboard layouts on the desktop and
  the console; displays; theme; time zone and clock; locale and language; users and groups; doas;
  logs and hardware. Has a map from Linux commands to OpenBSD's and the list of changes to ask about
  first. Triggers: install, update, upgrade, package, pkg_add, apt, pacman, service, daemon,
  systemctl, Wi-Fi, network, DNS, sound, volume, microphone, keyboard, layout, monitor, display,
  brightness, theme, timezone, time, locale, language, user, password, group, doas, sudo, logs.
---

# Administering OmakaseBSD

OpenBSD 8.0, unmodified, with OmakaseBSD's packages and the Omarchy
desktop on top. Packages come from OmakaseBSD's repository
(pkg.omakasebsd.org, amd64 and aarch64) first, then OpenBSD's. Linux
commands are not here; the map at the end has their counterparts.

## How to work

- Local documentation first. `man -k <word>` finds pages; `man <page>`,
  or `man <section> <page>`, reads one. A package's notes for OpenBSD:
  `/usr/local/share/doc/pkg-readmes/<package>`. Then
  https://www.openbsd.org/faq/ and https://man.openbsd.org. Linux
  how-tos are wrong here.
- Read before changing: `rcctl get <service>`, `cat /etc/<file>`,
  `pkg_info <package>`.
- Root is `doas`. The bash tool has no terminal, so doas there fails at
  once with "doas: a tty is required". Run root commands with the terminal
  tool, one per terminal, and let the user type the password:
  `{"action": "start", "command": "doas pkg_add htop", "description": "Type your password to install htop"}`.
  Never ask for a password in the chat. Check the result afterwards with
  an ordinary command in the bash tool.
- Before editing a file in /etc, keep a copy: `doas cp -p /etc/<file> /etc/<file>.orig`.

## Ask first

Say what will change and how to undo it, then wait for a yes, before:

- disks, partitions, filesystems and softraid: `disklabel`, `fdisk`,
  `newfs`, `bioctl`, `mount`, `umount`, `installboot`, `/etc/fstab`;
- the firewall: `pfctl`, `/etc/pf.conf`;
- `/etc/doas.conf` (see doas below);
- kernel settings: `sysctl <name>=<value>`, `/etc/sysctl.conf`;
- adding or removing users, changing groups or passwords;
- `reboot`, `shutdown`, `halt`, `zzz`, `ZZZ`.

Never run `sysupgrade`: OmakaseBSD pins one OpenBSD release and moves to
the next itself. In yolo mode Crush refuses the disk, firewall, reboot
and shutdown commands above and sysupgrade, with doas or without; the
user turns yolo off with ctrl+y to be asked instead.

## Packages

```sh
pkg_info -Q <word>                    # search the repositories
pkg_info -d <package>                 # description
pkg_info -m                           # what was installed by hand
pkg_info -L <package>                 # its files
pkg_info -E <file>                    # which package installed a file
doas pkg_add <package>                # install; pkg_add asks when several flavors match
doas pkg_add <stem>--<flavor>         # one flavor, e.g. vim--no_x11
doas pkg_delete <package>             # remove
doas pkg_delete -a                    # remove dependencies nothing needs anymore
```

- `PKG_PATH` (set in /etc/profile, and by doas.conf for doas) puts
  OmakaseBSD's repository before OpenBSD's. Keep it.
- After installing, read what pkg_add printed and
  `/usr/local/share/doc/pkg-readmes/<package>` if it exists: services to
  enable, groups to join.
- Update everything with `omakase-update`, as the user, in the terminal
  tool: OpenBSD's base patches (syspatch), then all packages
  (`pkg_add -u`), then the agents' skills. The desktop's Update menu runs
  the same. A base patch may need a reboot: ask.
- Firmware for Wi-Fi, graphics and other devices: `doas fw_update`.
- The desktop installs a feature's packages the first time it is used
  (`omarchy-require-pkg`). Keep the default set small: do not install
  things ahead of use.
- No AUR, Flatpak, Snap or Docker. Software OpenBSD does not package is
  built by hand into `~/.local` or made into a port.

## Services

```sh
rcctl ls on                           # enabled; also: started, failed
rcctl check <service>
rcctl get <service>                   # flags and settings
doas rcctl enable <service>
doas rcctl start <service>            # also: stop, restart, disable
doas rcctl set <service> flags <flags>
```

Daemons' scripts are in /etc/rc.d; rcctl writes /etc/rc.conf.local.
Logs: /var/log/messages; /var/log/daemon and /var/log/authlog are
root's (`doas tail /var/log/daemon`).

## Network

```sh
ifconfig                              # interfaces and addresses
ifconfig wlan                         # Wi-Fi interfaces
route -n show -inet                   # routes
cat /etc/resolv.conf                  # DNS servers
doas ifconfig <if> scan               # Wi-Fi networks in range
doas sh /etc/netstart <if>            # apply /etc/hostname.<if>
```

- Join a Wi-Fi network: Setup > Network > Wi-Fi in the desktop, or
  `omarchy-network-wifi-join` in the terminal tool. By hand, add to
  `/etc/hostname.<if>` a line `join "<name>" wpakey "<key>"` before
  `inet autoconf`, then run netstart. The file keeps a list of networks
  that are joined by themselves.
- No Wi-Fi interface: its firmware is missing. Connect a cable and run
  `doas fw_update`. dmesg shows the error.
- DNS: resolvd writes /etc/resolv.conf from DHCP. `omarchy dns` sets a
  provider (Setup > Network > DNS).
- Host name: /etc/myname, or `omarchy setup hostname`.
- Restart Wi-Fi: `omarchy restart wifi`.

## Sound

sndiod is the sound server. In the desktop PipeWire plays to it, and the
volume keys, the bar and the audio panel work on PipeWire.

```sh
sndioctl                              # sndiod's controls
sndioctl output.level=0.5             # volume, 0 to 1
sndioctl output.mute=0
doas rcctl set sndiod flags -f rsnd/0 -F rsnd/1   # prefer device 1 (e.g. USB), fall back to 0
omarchy restart audio                 # restart sndiod and PipeWire
```

Recording from microphones and cameras is off by default. Turning it on
is a sysctl, so ask: `doas sysctl kern.audio.record=1` and
`kern.video.record=1`, kept across reboots in /etc/sysctl.conf.

## Keyboard

- Desktop: Setup > Keyboard, or `omarchy setup keyboard` (in the terminal
  tool). It writes `~/.config/omarchy/keyboard-layouts`, which Hyprland
  reads:

  ```
  XKBLAYOUT=us,sk
  XKBVARIANT=,qwerty
  XKBOPTIONS=grp:alt_shift_toggle
  ```

  Editing the file works too; then `hyprctl reload`. Until it exists the
  desktop takes the console's layout. Repeat rate and touchpad:
  `~/.config/hypr/input.lua` (omarchy skill, hyprland.md).
- Console: `kbd -l` lists the layouts, `doas kbd <layout>` sets one now
  (e.g. `doas kbd sk`), and `/etc/kbdtype`, one line with the layout,
  keeps it across reboots.

## Displays

```sh
hyprctl monitors all                  # outputs and their modes
omarchy hyprland monitor scaling --monitor <name> 1.5
omarchy hyprland monitor resolution --monitor <name> 2560x1440@60
omarchy display text size 12          # text size everywhere, 9 to 20
```

Anything else goes in `~/.config/hypr/monitors.lua` (omarchy skill,
hyprland.md). Brightness: the keys. Monitors plugged in after the
desktop started are not seen yet: log out and in again.

## Theme

```sh
omarchy theme list
omarchy theme set <name>
omarchy theme bg next                 # next background
omarchy font set <name>
```

Custom themes and fonts: omarchy skill, theming.md.

## Time zone and clock

- Desktop: Setup > Region > Timezone.
- By hand: `doas ln -sf /usr/share/zoneinfo/<Area>/<City> /etc/localtime`,
  then `date`. The zones are listed in /usr/share/zoneinfo/zone.tab.
- ntpd keeps the clock: `ntpctl -s status`. `omarchy update time`
  restarts it.

## Locale and language

- OpenBSD knows C and UTF-8 character sets only, and its own programs
  speak English. Packages (GTK, Firefox) follow `LANG`.
- Variables for the desktop and login shells go in `~/.profile`, e.g.
  `export LANG=sk_SK.UTF-8`; the desktop reads it at the next login.
  `locale -a` lists the names.
- The desktop's own language is the code in `~/.config/omarchy/language`
  (codes: `omarchy language list`). `omarchy language <code>` sets it, but
  the `LANG` it writes to `~/.config/uwsm/env.d` is not read here: set
  `LANG` in `~/.profile` too.

## Users and groups

```sh
id <user>                             # groups
doas adduser                          # new user, asks questions (terminal tool)
doas useradd -m -G wheel -s /bin/ksh <user>   # same, at once; then doas passwd <user>
doas usermod -G <group> <user>        # add to a group
doas userdel -r <user>                # remove with the home directory
passwd                                # the user's own password
```

The desktop's user is in wheel (doas, suspend), _seatd (display and
input) and _shutdown (reboot and power off). The first console starts
the desktop for one user (/etc/ttys). The disk's passphrase is not the
login password: changing one leaves the other. All of this: ask first.

## doas

/etc/doas.conf on OmakaseBSD:

```
permit persist setenv { PKG_PATH=http://pkg.omakasebsd.org/%v/packages/%a/:installpath } :wheel
```

Members of wheel, with their password, remembered for a few minutes in
the same terminal; PKG_PATH for pkg_add. Change it only when asked, on a
copy: edit `/tmp/doas.conf`, check it with `doas -C /tmp/doas.conf`, then
`doas install -m 600 -o root -g wheel /tmp/doas.conf /etc/doas.conf`. A
broken file leaves no way to become root but `su -`.

## Logs and hardware

```sh
dmesg                                 # kernel messages and devices
sysctl hw.model hw.ncpuonline hw.physmem
sysctl hw.sensors                     # temperatures, battery, lid
apm                                   # battery and power
usbdevs
tail -n 50 /var/log/messages
tail -n 50 ~/.omarchy-session.log     # the desktop session
```

A crashed program leaves `<name>.core` in its working directory, unless
core dumps are off (the desktop turns them off: `ulimit -c 0`).
`lldb <program> -c <name>.core`, then `bt`.

## Linux to OpenBSD

| Linux | OpenBSD |
|---|---|
| `sudo` | `doas` |
| `apt install`, `pacman -S` | `doas pkg_add` |
| `apt search`, `pacman -Ss` | `pkg_info -Q` |
| `apt upgrade`, `pacman -Syu` | `omakase-update` |
| `dpkg -S`, `pacman -Qo` | `pkg_info -E` |
| `systemctl enable --now x` | `doas rcctl enable x && doas rcctl start x` |
| `systemctl status x` | `rcctl check x` |
| `journalctl` | /var/log/messages, /var/log/daemon |
| `ip addr`, `ip route` | `ifconfig`, `route -n show` |
| `nmcli`, `iwctl` | `ifconfig <if> scan`, /etc/hostname.<if> |
| `ss -tlnp`, `netstat -tlnp` | `netstat -an -f inet`, `fstat` |
| `pactl`, `wpctl`, `amixer` | `sndioctl`, `mixerctl` |
| `localectl set-keymap` | `kbd`, /etc/kbdtype |
| `timedatectl set-timezone` | `ln -sf /usr/share/zoneinfo/... /etc/localtime` |
| `lsblk`, `fdisk -l` | `sysctl hw.disknames`, `disklabel sd0` |
| `lspci`, `lsusb` | `pcidump`, `usbdevs` |
| `free -h` | `top`, `vmstat` |
| `cryptsetup` | `bioctl` |
| `iptables`, `nft`, `ufw` | `pfctl`, /etc/pf.conf |
| `/proc`, `/sys` | `sysctl`, `dmesg`, `fstat`, `ps` |
| `strace` | `ktrace`, `kdump` |
| `gdb` | `lldb` |
