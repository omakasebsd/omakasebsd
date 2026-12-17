COMMENT =		formatter, linter and language server for web projects

V =			2.6.11
DIST_TUPLE +=		github biomejs biome \
			522d2c6b2754ca231033724e250a231de2c1bd87 .
DIST_TUPLE +=		github react react \
			78c2d377d79a7284339fc24b560dd503daf314cc \
			modcargo-git/react
PKGNAME =		biome-${V}
CATEGORIES =		devel
HOMEPAGE =		https://biomejs.dev/
PERMIT_PACKAGE =	Yes

WANTLIB += ${MODCARGO_WANTLIB} m

MODULES =		devel/cargo
CONFIGURE_STYLE =	cargo
SEPARATE_BUILD =	Yes
DPB_PROPERTIES =	parallel

MODCARGO_ENV +=		BIOME_VERSION=${V}
MODCARGO_BUILD_ARGS =	-p biome_cli
MODCARGO_TEST_ARGS =	-p biome_cli
MODCARGO_INSTALL =	No

.include "crates.inc"

post-patch:
	sed -i 's/fs::set_times(path, /fs::File::open(path)?.set_times(/' \
		${WRKSRC}/crates/biome_*_analyze/build.rs

do-install:
	${INSTALL_PROGRAM} ${MODCARGO_TARGET_DIR}/release/biome ${PREFIX}/bin

.include <bsd.port.mk>
