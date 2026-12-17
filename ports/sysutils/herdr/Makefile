# Zig is a build dependency, and the build script of the bundled terminal
# library knows these two OpenBSD targets (see the patches below)
ONLY_FOR_ARCHS =	amd64 arm64

COMMENT =		terminal workspace manager for AI coding agents

V =			0.9.5

DIST_TUPLE +=		github herdrdev herdr v${V} .

# Herdr builds its terminal emulation, libghostty-vt, from the Ghostty
# source in vendor/libghostty-vt with `zig build`, and zig fetches these
# packages from the network. They come as distfiles instead, with the URLs
# of vendor/libghostty-vt/build.zig.zon and pkg/*/build.zig.zon:
# uucode (Unicode tables), highway (SIMD), wuffs and its test images
# pixels (Kitty graphics), the themes, which the build file asks for but
# does not install with the library, translate-c and aro, which translate-c
# needs (the C header of wuffs).
DIST_TUPLE +=		codeberg vancluever translate-c \
			4e879eb8aba615de112eabd1231ea6e01920cead .
DIST_TUPLE +=		github vancluever arocc \
			f97cdfc3779aec4b242299e2fc9a1c828c3547c6 .

UUCODE_ID =		2826a37a4562284fdacd8fa029d49509cc9bffcd
HIGHWAY_ID =		66486a10623fa0d72fe91260f96c892e41aceb06

SITES.ghostty =		https://deps.files.ghostty.org/
DISTFILES.ghostty =	uucode-${UUCODE_ID}.tar.gz \
			highway-${HIGHWAY_ID}.tar.gz \
			wuffs-7411f488fe2e2c205c3d3b3d28638b7356522930.tar.gz \
			pixels-12207ff340169c7d40c570b4b6a97db614fe47e0d83b5801a932dcd44917424c8806.tar.gz \
			ghostty-themes-release-20260831-151010-752a9c0.tgz

# The directory of each package under ZIG_PKGDIR is its hash in
# build.zig.zon. Change them together with the distfiles above when the
# vendored libghostty-vt changes.
UUCODE_HASH =		uucode-0.2.0-ZZjBPlK5VADj7fdoq7G8LIHzD5o6FSkcBXXrRWr4jnrA
HIGHWAY_HASH =		N-V-__8AAGmZhABbsPJLfbqrh6JTHsXhY6qCaLAQyx25e0XE
WUFFS_HASH =		N-V-__8AAP5JWgCGP_AD0teWpa4krRvE9VPZzvviGdbmN4jI
PIXELS_HASH =		N-V-__8AADYiAAB_80AWnH1AxXC0tql9thT-R-DYO1gBqTLc
THEMES_HASH =		N-V-__8AAEFmBABuDGOKxAI6VMg41b9euMZ-z7HS9EcUdaor
TRANSLATE_C_HASH =	translate_c-0.0.0-Q_BUWhVNBwDOEcIqub4VFPJPB6D9dgwzUMHTX5KWr8Xr
ARO_HASH =		aro-0.0.0-JSD1Qk6lNgDdcDV4Vh7Sfy-34m2TluIVOdPzMmj_0BjX

CATEGORIES =		sysutils

HOMEPAGE =		https://herdr.dev/

# Apache 2.0
PERMIT_PACKAGE =	Yes

WANTLIB += ${MODCARGO_WANTLIB} m

MODULES =		devel/cargo

# Herdr asks for exactly Zig 0.16.0, which is what OpenBSD 8.0 has
BUILD_DEPENDS +=	lang/zig

CONFIGURE_STYLE =	cargo
SEPARATE_BUILD =	Yes
DPB_PROPERTIES =	parallel

# The objects that zig compiles have no landing pads for indirect branches,
# and lang/zig links its own programs with -z nobtcfi for that reason. The
# program is linked by cc, so it needs the same.
USE_NOBTCFI =		Yes

ZIG_PKGDIR =		${WRKDIR}/zig-packages

# crates/ghostty-vt/build.rs reads ZIG and LIBGHOSTTY_VT_ZIG_SYSTEM_DIR;
# with the latter it runs `zig build --system`, which does not use the
# network and fails when a package is missing from ZIG_PKGDIR.
MAKE_ENV +=		ZIG=${LOCALBASE}/bin/zig \
			LIBGHOSTTY_VT_ZIG_SYSTEM_DIR=${ZIG_PKGDIR} \
			ZIG_GLOBAL_CACHE_DIR=${WRKBUILD}/zig-global-cache \
			ZIG_LOCAL_CACHE_DIR=${WRKBUILD}/zig-local-cache

# patches/ has two changes for OpenBSD, both for upstream too
# (herdrdev/herdr; its issue 4516 asked the same for FreeBSD and was
# closed as a feature request):
#
# - crates/ghostty-vt/build.rs: zig_target() maps the Rust target to the
#   Zig one and panics on any it does not list ("unsupported target for
#   libghostty-vt build: x86_64-unknown-openbsd"). The patch adds
#   x86_64-unknown-openbsd and aarch64-unknown-openbsd. Zig 0.16.0 builds
#   the library for OpenBSD without a change.
#
# - src/platform/fallback.rs: the platform module for systems other than
#   Linux, macOS and Windows no longer has everything the program takes
#   from it, so the build stops with ten errors of the kind "E0425: cannot
#   find function `create_config_temporary` in module `crate::platform`".
#   The patch gives it, on Unix, the four client stream items of
#   unix_common, the five functions for writing a configuration file
#   (those of the Linux module without the extended attributes) and
#   foreground_process_group_id_for_tty_fd() with tcgetpgrp(3). Suggested
#   upstream: build the fallback module in CI for one more Unix target, so
#   that it keeps compiling.
#
# What stays as upstream's fallback has it, without OpenBSD code: Herdr
# does not look at the processes of a pane (their names, working directory
# and foreground job), does not use the clipboard, does not open URLs and
# does not detach its server into a session of its own. An OpenBSD module
# beside src/platform/linux.rs, with sysctl(2) kern.proc for the
# processes, would be the next step; that is more than a patch.

.include "crates.inc"

# Stage each Zig package under ZIG_PKGDIR in a directory named by its hash,
# where `zig build --system` looks for it, as wayland/river does.
post-extract:
	mkdir -p ${ZIG_PKGDIR}
	mv ${WRKDIR}/uucode-${UUCODE_ID} ${ZIG_PKGDIR}/${UUCODE_HASH}
	mv ${WRKDIR}/highway-${HIGHWAY_ID} ${ZIG_PKGDIR}/${HIGHWAY_HASH}
	mv ${WRKDIR}/${WUFFS_HASH} ${ZIG_PKGDIR}/${WUFFS_HASH}
	mv ${WRKDIR}/pixels-d843c2714d32e15b48b8d7eeb480295af537f877 \
		${ZIG_PKGDIR}/${PIXELS_HASH}
	mv ${WRKDIR}/ghostty ${ZIG_PKGDIR}/${THEMES_HASH}
	mv ${WRKDIR}/translate-c ${ZIG_PKGDIR}/${TRANSLATE_C_HASH}
	mv ${WRKDIR}/arocc-f97cdfc3779aec4b242299e2fc9a1c828c3547c6 \
		${ZIG_PKGDIR}/${ARO_HASH}

# zig needs a larger stack than the default limit, as in lang/zig
do-build:
	@ulimit -s 16384 && ${MODCARGO_BUILD_TARGET}

do-install:
	${INSTALL_PROGRAM} ${MODCARGO_TARGET_DIR}/release/herdr ${PREFIX}/bin

.include <bsd.port.mk>
