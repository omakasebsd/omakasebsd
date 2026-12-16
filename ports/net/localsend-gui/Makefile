# only built and tested on 64-bit
ONLY_FOR_ARCHS =	${LP64_ARCHS}

COMMENT =		small LocalSend GUI

V =			0.1.1

DIST_TUPLE +=		github jooray localsend-rs-gui v${V} .
# The LocalSend core, which Cargo.toml takes from git at this tag, as a
# distfile of its own; patches/ point Cargo.toml at it in modcargo-git/.
DIST_TUPLE +=		github localsend localsend v1.19.1 \
			modcargo-git/localsend
PKGNAME =		localsend-gui-${V}

CATEGORIES =		net

HOMEPAGE =		https://github.com/jooray/localsend-rs-gui

# MIT or Apache 2.0
PERMIT_PACKAGE =	Yes

WANTLIB += ${MODCARGO_WANTLIB} m

MODULES =		devel/cargo

# The window is drawn by tiny-skia on the CPU; winit opens the Wayland client
# and xkbcommon libraries when it runs, so they are not linked; the others
# are for the icon and the .desktop file
RUN_DEPENDS =		devel/desktop-file-utils \
			wayland/wayland \
			x11/gtk+4,-guic \
			x11/xkbcommon

CONFIGURE_STYLE =	cargo
SEPARATE_BUILD =	Yes
DPB_PROPERTIES =	parallel

# patches/ has the OpenBSD change to the core, for upstream too: its TCP
# keepalive calls socket2's `with_interval`, which socket2 only has where
# the OS has TCP_KEEPINTVL, not on OpenBSD (E0599). Gating that one call
# with #[cfg(not(target_os = "openbsd"))] is all it takes; see also
# net/localsend-cli, and the app's scripts/openbsd-core.sh.

.include "crates.inc"

post-install:
	${INSTALL_DATA_DIR} ${PREFIX}/share/applications \
	    ${PREFIX}/share/icons/hicolor/256x256/apps
	${INSTALL_DATA} ${WRKSRC}/packaging/io.github.jooray.localsend-gui.desktop \
	    ${PREFIX}/share/applications/
	${INSTALL_DATA} ${WRKSRC}/packaging/icon/localsend-gui.png \
	    ${PREFIX}/share/icons/hicolor/256x256/apps/io.github.jooray.localsend-gui.png

.include <bsd.port.mk>
