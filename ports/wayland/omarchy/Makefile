COMMENT =	Omarchy desktop: Hyprland configuration, shell and themes

# master on 2026-12-13, which calls itself 4.0.0.alpha
GH_ACCOUNT =	basecamp
GH_PROJECT =	omarchy
GH_COMMIT =	3f284359768be4dce2bfe0ad23fd92bcfe515d6b
DISTNAME =	omarchy-4.0.0alpha0
PKGNAME =	omarchy-4.0.0alpha0
REVISION =	28

CATEGORIES =	wayland x11

HOMEPAGE =	https://omarchy.org/

# MIT
PERMIT_PACKAGE =	Yes

MODULES =	lang/python
MODPY_BUILDDEP =	No

# Omarchy's scripts are bash and written against the GNU tools. They find
# those under their usual names in ${COMPAT_DIR}, which only an Omarchy
# session has on its PATH.
#
# GTK programs take the theme's light or dark mode from GSettings, which
# needs dconf to reach them, and libadwaita takes it only from the portal.
# Adwaita's cursors are the pointer's theme (start-omarchy). The pickers
# of themes and backgrounds make their previews with vipsthumbnail.
# Screenshots are grim's, of an area slurp picks, and go to the clipboard
# with wl-copy, as do picked emoji and clipboard history. fzf is the
# pickers of Omarchy's terminal scripts. Themes, icons and shell plugins
# are installed with git clone. Sound is PipeWire, which plays to sndiod, and
# WirePlumber; xdg-desktop-portal brings them already. The bar's battery
# is UPower's, on the system bus (messagebus), which reads apmd. Updates
# are omakase-update's, which omarchy-update runs.
#
# What only one feature needs is not here: it is installed the first time
# the feature is used (omarchy-require-pkg). fastfetch for About,
# hyprpicker for the color picker, hyprsunset for Nightlight, tesseract
# for capturing text and localsend-gui for Share. Without
# ffmpegthumbnailer, video backgrounds have no previews.
RUN_DEPENDS =	devel/dconf \
		devel/git \
		devel/gsettings-desktop-schemas \
		fonts/jetbrains-mono \
		fonts/nerd-fonts/symbolsonly \
		graphics/ImageMagick \
		graphics/libvips \
		lang/gawk \
		misc/findutils \
		multimedia/pipewire/pipewire \
		multimedia/pipewire/wireplumber \
		net/socat \
		shells/bash \
		sysutils/coreutils \
		sysutils/flatpak/xdg-desktop-portal-gtk \
		sysutils/flock \
		sysutils/fzf \
		sysutils/upower \
		sysutils/ggrep \
		sysutils/inotify-tools \
		sysutils/omakase-update \
		textproc/gsed \
		textproc/jq \
		wayland/grim \
		wayland/hyprland \
		wayland/quickshell \
		wayland/slurp \
		wayland/wl-clipboard \
		x11/dbus \
		x11/gnome/adwaita-icon-theme \
		x11/gtk+3

PKG_ARCH =	*
NO_TEST =	Yes

OMARCHY_DIR =	${PREFIX}/share/omarchy
COMPAT_DIR =	${PREFIX}/libexec/omarchy/compat

# What of the tree a running desktop reads. The rest is the Arch installer,
# its tests, migrations and the manual.
OMARCHY_PARTS =	LICENSE applications bin config default etc/xkb icon.png \
		icon.txt icons install/helpers logo.svg logo.txt shell themes \
		version

OMARCHY_THEMES =	anduril-bluechip catppuccin catppuccin-latte ethereal \
			everforest flexoki-light gruvbox hackerman jade-horse \
			kanagawa last-horizon lumon lupine matte-black miasma nord \
			retro-82 ristretto rose-pine solitude starship tokyo-night \
			vantablack white

# Omarchy's commands that are ours instead, as Omarchy's work only on Arch:
# updates are OmakaseBSD's, base patches and packages (omarchy-update, and
# omarchy-update-available, by which the bar shows its update button);
# reboot, shutdown and suspend ask doas when the user may not run them
# (omarchy-privileged); the keyboard layout is picked from XKB's list
# (omarchy-setup-keyboard); screenshots are taken with grim
# (omarchy-capture-screenshot); sound is PipeWire on sndiod
# (omarchy-audio-session, omarchy-audio-output-volume,
# omarchy-restart-audio); battery, lid, backlight and camera are apm(8)'s,
# sensors, wsconsctl(8)'s and video(4)'s (omarchy-battery-*, omarchy-hw-*);
# DNS is resolv.conf and resolvd's (omarchy-dns); the timezone is a link
# from /etc/localtime (omarchy-menu-timezone); the last update is that of
# the packages or base patches (omarchy-version-pkgs); the network's state
# is route(8)'s and ifconfig(8)'s, and Wi-Fi is joined through
# /etc/hostname.if (omarchy-network-*, omarchy-restart-wifi); packages are
# pkg_info's, pkg_add's and pkg_delete's (omarchy-pkg-*); firmware is
# fw_update(8)'s (omarchy-update-firmware). What only one feature needs is
# installed the first time it is used (omarchy-require-pkg), and LocalSend
# receives through localsend-gui (omarchy-share-receive).
OMARCHY_BIN_FILES =	omarchy-audio-output-volume \
			omarchy-audio-session omarchy-battery-present \
			omarchy-battery-status \
			omarchy-capture-screenshot omarchy-dns \
			omarchy-hw-display omarchy-hw-laptop \
			omarchy-hw-laptop-closed omarchy-hw-webcam \
			omarchy-launch-passwords \
			omarchy-menu-timezone omarchy-network-status \
			omarchy-network-wifi-connected \
			omarchy-network-wifi-join omarchy-pkg-add \
			omarchy-pkg-drop omarchy-pkg-install \
			omarchy-pkg-missing omarchy-pkg-present \
			omarchy-pkg-remove omarchy-privileged \
			omarchy-require-pkg omarchy-restart-audio \
			omarchy-restart-wifi omarchy-share-receive \
			omarchy-setup-keyboard omarchy-update \
			omarchy-update-available omarchy-update-firmware \
			omarchy-version-pkgs

GNU_COREUTILS =	base64 basename cat chmod comm cp cut date df dirname du env \
		head install ln ls md5sum mkdir mktemp mv nproc numfmt od \
		paste printf readlink realpath rm seq sha1sum sha256sum shuf \
		sleep sort split stat stdbuf tac tail tee timeout touch tr \
		truncate uniq wc

# Interpreters and the tree's own location are spelled out all over it.
# The shell runs its commands in login shells. A login shell reads the
# user's .profile, which on OpenBSD sets PATH anew and loses Omarchy's
# commands, so they become plain shells.
do-build:
	cd ${WRKSRC} && \
	    grep -rIlE '^#! ?/|/usr/share/omarchy|/usr/bin/python3|/etc/pam.d/omarchy-lock-password|"-lc"' ${OMARCHY_PARTS} | \
	    xargs perl -pi -e ' \
		if ($$. == 1) { \
		    s,^\#! ?/bin/bash,\#!${LOCALBASE}/bin/bash,; \
		    s,^\#! ?/usr/bin/(env )?python3,\#!${MODPY_BIN},; \
		} \
		s,/usr/share/omarchy,${TRUEPREFIX}/share/omarchy,g; \
		s,/usr/bin/python3,${MODPY_BIN},g; \
		s/"bash", "-lc"/"bash", "-c"/g; \
		s,/etc/pam.d/omarchy-lock-password,${LOCALBASE}/libexec/quickshell-bsdauth,g; \
		close ARGV if eof;'
	find ${WRKSRC} -name '*.orig' -delete
# Where the desktop speaks about the system it is, it says OmakaseBSD, in
# every language: the Update menu's entry, the bar's pending updates, the
# cheat sheet's menu (whose binding a patch renames, which renames its
# translations' key here) and the first-run tips. Learn > Omarchy, the link to
# Omarchy's manual, keeps its name. Learn > Community, Omarchy's Discord,
# beside OmakaseBSD's own (in English in every language), says whose it is:
# "Omarchy community" in English, the word with "(Omarchy)" in the others.
	cd ${WRKSRC}/default/i18n && perl -0pi -e ' \
	    s/("update\.omarchy":\s*\{\s*"label":\s*)"[^"]*"/$$1"OmakaseBSD"/; \
	    if ($$ARGV =~ m{^en/}) { \
		s/("learn\.community":\s*\{\s*"label":\s*)"[^"]*"/$$1"Omarchy community"/; \
	    } else { \
		s/("learn\.community":\s*\{\s*"label":\s*"[^"]*)"/$$1 (Omarchy)"/; \
	    } \
	    s/^(\s*)"Omarchy menu":/$$1"OmakaseBSD menu":/m; \
	    s/^(\s*"(?:OmakaseBSD menu|bar\.pendingUpdates|firstRun\.(?:agent|keybindings)Body|ownerSetup\.tip\.(?:menu|themes|update))":\s*"[^"\n]*?)Omarchy/$$1OmakaseBSD/mg;' \
	    */*.json

do-install:
	${INSTALL_DATA_DIR} ${OMARCHY_DIR} ${COMPAT_DIR}
	cd ${WRKSRC} && pax -rw ${OMARCHY_PARTS} ${OMARCHY_DIR}
# No launchers of the web apps of proprietary services, nor their icons,
# nor those of gaming and Docker, which OpenBSD does not run. Of the coding
# agents' icons only Crush's stays, the one agent packaged for OpenBSD.
# Install > Web App still makes a launcher of any address.
	cd ${OMARCHY_DIR}/applications && rm -f -- Amap.desktop \
	    Basecamp.desktop Bilibili.desktop ChatGPT.desktop \
	    DeepSeek.desktop Discord.desktop "Google Contacts.desktop" \
	    "Google Maps.desktop" "Google Messages.desktop" \
	    "Google Photos.desktop" HEY.desktop Netflix.desktop Qwen.desktop \
	    Spotify.desktop Weibo.desktop WhatsApp.desktop X.desktop \
	    YouTube.desktop Zoom.desktop
	cd ${OMARCHY_DIR}/applications/icons && rm -f -- Amap.png Basecamp.png \
	    Battle.net.png Bilibili.png ChatGPT.png Docker.png \
	    "Google Contacts.png" "Google Maps.png" "Google Messages.png" \
	    "Google Photos.png" HEY.png Netflix.png "Retro Gaming.png" \
	    Weibo.png WhatsApp.png X.png YouTube.png Zoom.png \
	    omarchy-discord.png omarchy-spotify.png && \
	    for f in omarchy-agent-*.png; do \
		[ "$$f" = omarchy-agent-crush.png ] || rm -f -- "$$f"; \
	    done
	${INSTALL_DATA_DIR} ${OMARCHY_DIR}/amd64/applications
	${INSTALL_DATA} ${OMARCHY_DIR}/applications/Herdr.desktop \
	    ${OMARCHY_DIR}/amd64/applications
	${INSTALL_DATA_DIR} ${PREFIX}/share/fonts/omarchy
	${INSTALL_DATA} ${WRKSRC}/default/fonts/omarchy/omarchy.ttf \
	    ${PREFIX}/share/fonts/omarchy
# OmakaseBSD's marks: its font, whose fugu at U+E900 the bar's menu button
# and the drawn wallpapers use, and the fugu and wordmark as text in place
# of Omarchy's for the About window and the terminal. All three are made
# by artwork/font/build.py in OmakaseBSD's repository.
	${INSTALL_DATA_DIR} ${PREFIX}/share/fonts/omakasebsd
	${INSTALL_DATA} ${FILESDIR}/omakasebsd.ttf ${PREFIX}/share/fonts/omakasebsd
	${INSTALL_DATA} ${FILESDIR}/omakasebsd-icon.txt ${OMARCHY_DIR}/icon.txt
	${INSTALL_DATA} ${FILESDIR}/omakasebsd-logo.txt ${OMARCHY_DIR}/logo.txt
# The screen Reboot and Shut Down fade to (the shell's ShutdownCover), with
# the fugu in place of Omarchy's logo; made by artwork/shutdown/build.sh.
	${INSTALL_DATA} ${FILESDIR}/omakasebsd-shutdown.png \
	    ${OMARCHY_DIR}/default/plymouth/shutdown.png
	# The About window's fastfetch configuration, Omarchy's /etc/fastfetch
	# one with OpenBSD's ages and versions.
	${INSTALL_DATA_DIR} ${OMARCHY_DIR}/etc/fastfetch
	${INSTALL_DATA} ${FILESDIR}/fastfetch.jsonc \
	    ${OMARCHY_DIR}/etc/fastfetch/config.jsonc
# The themes' previews are screens of an OmakaseBSD desktop rather than of
# Omarchy's, made with artwork/previews/stage.sh.
.for t in ${OMARCHY_THEMES}
	${INSTALL_DATA} ${FILESDIR}/previews/$t.png ${OMARCHY_DIR}/themes/$t/preview.png
.endfor
.for f in ${OMARCHY_BIN_FILES}
	${SUBST_PROGRAM} ${FILESDIR}/$f ${OMARCHY_DIR}/bin/$f
.endfor
.for t in ${GNU_COREUTILS}
	ln -s ${LOCALBASE}/bin/g$t ${COMPAT_DIR}/$t
.endfor
.for t in awk find grep sed xargs
	ln -s ${LOCALBASE}/bin/g$t ${COMPAT_DIR}/$t
.endfor
.for f in brightnessctl busctl gum ionice magick setpriv setsid systemd-cat systemd-run xdg-terminal-exec
	${SUBST_PROGRAM} ${FILESDIR}/$f ${COMPAT_DIR}/$f
.endfor
# omakasebsd-ai-setup is Setup > AI: a Routstr wallet topped up over
# Lightning, and Crush's and Hermes' providers on it. routstrd, which pulls
# in Node.js, is installed the first time it is used (omarchy-require-pkg);
# jq and curl (through git) are here already.
.for f in start-omarchy omarchy-setup-user omakasebsd-ai-setup
	${SUBST_PROGRAM} ${FILESDIR}/$f ${PREFIX}/bin/$f
.endfor
	${INSTALL_DATA_DIR} ${OMARCHY_DIR}/config/fontconfig/conf.d
	${INSTALL_DATA} ${FILESDIR}/50-omarchy.conf \
	    ${OMARCHY_DIR}/config/fontconfig/conf.d
	${SUBST_PROGRAM} ${FILESDIR}/autologin ${PREFIX}/libexec/omarchy/autologin
	${SUBST_PROGRAM} ${FILESDIR}/end-sessions \
	    ${PREFIX}/libexec/omarchy/end-sessions
# The coding agents. Omarchy's skills, patched for OpenBSD, and two of
# OmakaseBSD's: what it is (omakasebsd) and how to administer it
# (omakasebsd-admin). omarchy-make-game builds games for Game Vibes, which is
# not on the desktop. setup-agents links the skills into each agent's
# directory, and gives Crush OmakaseBSD's instructions (CRUSH.md) and
# settings (crush.json). The settings take doas, pkg_add, pkg_delete,
# ifconfig, route and netstat off Crush's list of dangerous commands, so
# that root commands run in its terminal, where the user types the doas
# password; add the commands of disks, booting and power to the list, which
# yolo mode refuses; and run the system's own ls, sed and the like instead
# of Crush's built-in copies.
	rm -r ${OMARCHY_DIR}/default/agents/skills/omarchy-make-game
.for s in omakasebsd omakasebsd-admin
	${INSTALL_DATA_DIR} ${OMARCHY_DIR}/default/agents/skills/$s
	${INSTALL_DATA} ${FILESDIR}/skills/$s/SKILL.md \
	    ${OMARCHY_DIR}/default/agents/skills/$s
.endfor
	${INSTALL_DATA_DIR} ${OMARCHY_DIR}/default/agents/crush
	${INSTALL_DATA} ${FILESDIR}/crush/CRUSH.md ${FILESDIR}/crush/crush.json \
	    ${OMARCHY_DIR}/default/agents/crush
	${SUBST_PROGRAM} ${FILESDIR}/setup-agents \
	    ${PREFIX}/libexec/omarchy/setup-agents

.include <bsd.port.mk>
