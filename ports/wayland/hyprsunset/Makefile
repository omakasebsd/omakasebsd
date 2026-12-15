COMMENT =	blue light filter for Hyprland

GH_ACCOUNT =	hyprwm
GH_PROJECT =	hyprsunset
GH_TAGNAME =	v0.4.0

CATEGORIES =	wayland

HOMEPAGE =	https://github.com/hyprwm/hyprsunset

# BSD
PERMIT_PACKAGE =	Yes

WANTLIB += ${COMPILER_LIBCXX} c epoll-shim hyprlang hyprutils m
WANTLIB += pthread wayland-client wayland-cursor

# C++26
COMPILER =	base-clang ports-clang

MODULES =	devel/cmake

BUILD_DEPENDS =	wayland/hyprland-protocols \
		wayland/hyprwayland-scanner \
		wayland/wayland-protocols

LIB_DEPENDS =	devel/epoll-shim \
		wayland/hyprlang \
		wayland/hyprutils \
		wayland/wayland

# The CMake file adds -fexperimental-library, and so -lc++experimental, where
# libc++ has no std::chrono::zoned_time, as on OpenBSD; the source is patched
# not to need it, and there is no such library.
CONFIGURE_ARGS =	-DHAVE_STD_ZONED_TIME=ON

NO_TEST =	Yes

.include <bsd.port.mk>
