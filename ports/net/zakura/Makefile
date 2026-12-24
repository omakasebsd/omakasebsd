# the bundled RocksDB is 64-bit only
ONLY_FOR_ARCHS =	${LP64_ARCHS}

COMMENT =		Zcash full node

V =			1.11.0
CRATE =			zakura
DISTNAME =		${CRATE}-${V}

DISTFILES =		${DISTNAME}${EXTRACT_SUFX}{${CRATE}/${V}/download}
SITES =			https://crates.io/api/v1/crates/

CATEGORIES =		net

HOMEPAGE =		https://github.com/zakura-core/zakura

# MIT or Apache 2.0
PERMIT_PACKAGE =	Yes

WANTLIB += ${MODCARGO_WANTLIB} ${COMPILER_LIBCXX} m

MODULES =		devel/cargo

CONFIGURE_STYLE =	cargo
SEPARATE_BUILD =	Yes
DPB_PROPERTIES =	parallel

MODCARGO_ENV +=		GIT_CEILING_DIRECTORIES=${WRKDIR}

# RocksDB and libsecp256k1 are built from the sources in their
# crates; RocksDB is built without bzip2 and zlib compression

.include "crates.inc"

post-install:
	${INSTALL_DATA_DIR} ${PREFIX}/share/examples/zakura
	${SUBST_DATA} ${FILESDIR}/zakura.toml \
		${PREFIX}/share/examples/zakura/zakura.toml

.include <bsd.port.mk>
