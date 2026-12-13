COMMENT =	toolkit for building desktop shells with QtQuick

# The commit Omarchy builds: master, seven commits past v0.3.2.
GH_ACCOUNT =	quickshell-mirror
GH_PROJECT =	quickshell
GH_COMMIT =	2b4501a282689792b62e94f3fb30d8f512324fe6
DISTNAME =	quickshell-0.3.2pl7
PKGNAME =	quickshell-0.3.2pl7
REVISION =	2

CATEGORIES =	wayland x11

HOMEPAGE =	https://quickshell.org/

# LGPLv3 only
PERMIT_PACKAGE =	Yes

# C++20
COMPILER =	base-clang ports-clang

MODULES =	devel/cmake \
		x11/qt6

WANTLIB += ${COMPILER_LIBCXX} EGL GL Qt6Core Qt6DBus Qt6Gui Qt6Network
WANTLIB += Qt6OpenGL Qt6Qml Qt6QmlMeta Qt6QmlModels Qt6QmlWorkerScript
WANTLIB += Qt6Quick Qt6WaylandClient Qt6Widgets c drm gbm gio-2.0
WANTLIB += glib-2.0 gobject-2.0 intl m pipewire-0.3 polkit-agent-1
WANTLIB += polkit-gobject-1 wayland-client wayland-cursor xcb
WANTLIB += xkbcommon

BUILD_DEPENDS =	devel/cli11 \
		graphics/spirv-tools \
		graphics/vulkan-headers \
		wayland/wayland-protocols \
		x11/qt6/qtshadertools

LIB_DEPENDS =	devel/glib2 \
		multimedia/pipewire/pipewire,-libs \
		sysutils/polkit \
		wayland/wayland \
		x11/qt6/qtdeclarative \
		x11/xkbcommon

# SVG icons, and the Wayland platform plugin
RUN_DEPENDS =	x11/qt6/qtsvg \
		x11/qt6/qtwayland

# No greetd on OpenBSD; no cpptrace or jemalloc in ports. The Bluetooth
# and network modules talk to BlueZ and NetworkManager over D-Bus and find
# nobody there, but shells import them. There is no PAM either: the Pam
# module is patched to ask for the password once and have
# quickshell-bsdauth check it with BSD Authentication.
CONFIGURE_ARGS =	-DDISTRIBUTOR="OmakaseBSD" \
			-DDISTRIBUTOR_DEBUGINFO_AVAILABLE=NO \
			-DCRASH_HANDLER=OFF \
			-DUSE_JEMALLOC=OFF \
			-DSERVICE_GREETD=OFF \
			-DINSTALL_QML_PREFIX=lib/qt6/qml

# wayland-client is linked by name, without its directory
MODCMAKE_LDFLAGS =	-L${LOCALBASE}/lib

NO_TEST =	Yes

post-build:
	${CC} ${CFLAGS} -o ${WRKBUILD}/quickshell-bsdauth \
	    -DGNOME_KEYRING_DAEMON=\"${LOCALBASE}/bin/gnome-keyring-daemon\" \
	    ${FILESDIR}/quickshell-bsdauth.c

# setgid auth by the packing list, as auth_userokay(3) needs
post-install:
	${INSTALL_PROGRAM} ${WRKBUILD}/quickshell-bsdauth ${PREFIX}/libexec/

.include <bsd.port.mk>
