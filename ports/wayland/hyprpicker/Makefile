COMMENT =	color picker for Wayland compositors

GH_ACCOUNT =	hyprwm
GH_PROJECT =	hyprpicker
GH_TAGNAME =	v0.4.8

CATEGORIES =	wayland

HOMEPAGE =	https://github.com/hyprwm/hyprpicker

# BSD
PERMIT_PACKAGE =	Yes

WANTLIB += ${COMPILER_LIBCXX} c cairo epoll-shim glib-2.0 gobject-2.0 harfbuzz
WANTLIB += hyprutils intl jpeg m pango-1.0 pangocairo-1.0 pthread
WANTLIB += wayland-client wayland-cursor xkbcommon

# C++23
COMPILER =	base-clang ports-clang

MODULES =	devel/cmake

BUILD_DEPENDS =	wayland/hyprwayland-scanner \
		wayland/wayland-protocols

LIB_DEPENDS =	devel/epoll-shim \
		devel/pango \
		graphics/cairo \
		graphics/jpeg \
		wayland/hyprutils \
		wayland/wayland \
		x11/xkbcommon

CONFIGURE_ARGS =	-DCMAKE_INSTALL_MANDIR=man

NO_TEST =	Yes

.include <bsd.port.mk>
