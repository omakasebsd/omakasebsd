ONLY_FOR_ARCHS =	${LP64_ARCHS}

COMMENT =		Zcash indexer and light wallet server

DIST_TUPLE +=		github zcashlabs ztreamer \
			2f43358973aa4cc2b66e86bfe09238de4d82ec6b .
PKGNAME =		ztreamer-0.4.4pre20261218

CATEGORIES =		net

HOMEPAGE =		https://github.com/zcashlabs/ztreamer

PERMIT_PACKAGE =	Yes

WANTLIB += ${MODCARGO_WANTLIB} ${COMPILER_LIBCXX} m

MODULES =		devel/cargo

BUILD_DEPENDS =		devel/protobuf

CONFIGURE_STYLE =	cargo
SEPARATE_BUILD =	Yes
DPB_PROPERTIES =	parallel

MODCARGO_ENV +=		GIT_CEILING_DIRECTORIES=${WRKDIR}
MODCARGO_BUILD_ARGS =	-p ztreamerd --locked
MODCARGO_INSTALL_ARGS =	--locked
MODCARGO_INSTALL_TARGET_PATHS =	bin/ztreamerd
MODCARGO_TEST_ARGS =	--workspace --locked

.include "crates.inc"

post-install:
	${INSTALL_DATA_DIR} ${PREFIX}/share/examples/ztreamer
	${SUBST_DATA} ${FILESDIR}/ztreamer.toml \
		${PREFIX}/share/examples/ztreamer/ztreamer.toml
	${INSTALL_DATA_DIR} ${PREFIX}/share/examples/login.conf.d
	${INSTALL_DATA} ${FILESDIR}/ztreamerd.login \
		${PREFIX}/share/examples/login.conf.d/ztreamerd

.include <bsd.port.mk>
