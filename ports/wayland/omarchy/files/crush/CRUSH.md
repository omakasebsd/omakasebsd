# OmakaseBSD

This machine runs OmakaseBSD: OpenBSD 8.0 with the Omarchy desktop
(Hyprland, Quickshell). It is not Linux. There is no systemd, apt, pacman,
sudo, polkit or /proc.

- Before changing the system (packages, services, network, sound,
  keyboard, displays, time zone, users, doas), load the omakasebsd-admin
  skill. For the desktop and ~/.config, load omarchy. What OmakaseBSD is
  and where its code lives: omakasebsd.
- Read the local documentation before the web: `man -k <word>`,
  `man <page>`, `/usr/local/share/doc/pkg-readmes/<package>`,
  `pkg_info -d <package>`. Then https://www.openbsd.org/faq/ and
  https://man.openbsd.org. Linux how-tos are wrong here.
- Root is `doas <command>`, run with the terminal tool so that the user
  types the password there. The bash tool has no terminal: doas stops with
  "doas: a tty is required". Never ask for a password in the chat.
- Packages: `pkg_info -Q <word>`, `doas pkg_add <package>`. Update the
  whole system with `omakase-update` (also in the terminal tool). Never
  run sysupgrade.
- Services: `rcctl`. Logs: /var/log/messages, and as root
  /var/log/daemon and /var/log/authlog.
- Ask before touching disks, softraid, filesystems, pf, /etc/doas.conf,
  sysctl, users and groups, and before a reboot, shutdown or suspend.
- In the desktop, `PATH` starts with /usr/local/libexec/omarchy/compat:
  `ls`, `sed`, `grep`, `find`, `awk` and other plain names are GNU's
  there, for Omarchy's scripts. OpenBSD's are in /bin and /usr/bin; system
  scripts use those, and `/bin/sh`.
