ONLY_FOR_ARCHS =	${LP64_ARCHS}

COMMENT =		Zcash indexer for wallets and block explorers

DIST_TUPLE +=		github ZcashFoundation zinder v0.44.0 .

CATEGORIES =		net

HOMEPAGE =		https://zinder.zfnd.org/

PERMIT_PACKAGE =	Yes

WANTLIB += ${MODCARGO_WANTLIB} ${COMPILER_LIBCXX} bz2 m z zstd

MODULES =		devel/cargo lang/clang
MODCLANG_COMPILER_LINKS = No

BUILD_DEPENDS =		devel/cmake/core
LIB_DEPENDS =		archivers/bzip2 \
			archivers/zstd

CONFIGURE_STYLE =	cargo
SEPARATE_BUILD =	Yes
DPB_PROPERTIES =	parallel

MODCARGO_ENV +=		LIBCLANG_PATH=${LOCALBASE}/llvm${MODCLANG_VERSION}/lib \
			LD_LIBRARY_PATH=${LOCALBASE}/llvm${MODCLANG_VERSION}/lib \
			CXXFLAGS="${CXXFLAGS} -I${LOCALBASE}/include"
MODCARGO_RUSTFLAGS +=	-L${LOCALBASE}/lib
MODCARGO_BUILD_ARGS =	-p zinder --locked --ignore-rust-version
MODCARGO_INSTALL_ARGS =	--locked --ignore-rust-version
MODCARGO_INSTALL_TARGET_PATHS =	services/zinder
MODCARGO_TEST_ARGS =	-p zinder --locked --ignore-rust-version

.include "crates.inc"

post-install:
	${INSTALL_DATA_DIR} ${PREFIX}/share/examples/zinder
	${SUBST_DATA} ${FILESDIR}/zinder.toml \
		${PREFIX}/share/examples/zinder/zinder.toml
	${INSTALL_DATA_DIR} ${PREFIX}/share/examples/login.conf.d
	${INSTALL_DATA} ${FILESDIR}/zinder.login \
		${PREFIX}/share/examples/login.conf.d/zinder

.include <bsd.port.mk>
