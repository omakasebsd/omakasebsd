# the bundled indexes map their files with 64-bit offsets
ONLY_FOR_ARCHS =	${LP64_ARCHS}

COMMENT =		Zcash light wallet indexer

V =			1.3.0

# zingod is not on crates.io. Two of its dependencies are forks
# that Cargo.lock takes from git; they come as distfiles of their own,
# and patches/ point Cargo.toml at them in modcargo-git/.
DIST_TUPLE +=		github zingolabs zingod v${V} .
DIST_TUPLE +=		github elicbarbieri zebra \
			a7cf40f2ce8b23189c0a3d1f4da7ba28e2246f90 \
			modcargo-git/zebra
DIST_TUPLE +=		github elicbarbieri librustzcash \
			5e1a6bba72146c40976dd464525125a4338e3e7a \
			modcargo-git/librustzcash

CATEGORIES =		net

HOMEPAGE =		https://github.com/zingolabs/zingod

# Apache 2.0
PERMIT_PACKAGE =	Yes

WANTLIB += ${MODCARGO_WANTLIB} m zstd

MODULES =		devel/cargo

# tonic-prost-build runs protoc
BUILD_DEPENDS =		devel/protobuf

# the cargo module has zstd-sys link the system library
LIB_DEPENDS =		archivers/zstd
MODCARGO_RUSTFLAGS +=	-L${LOCALBASE}/lib

CONFIGURE_STYLE =	cargo
SEPARATE_BUILD =	Yes
DPB_PROPERTIES =	parallel

MODCARGO_INSTALL_TARGET_PATHS =	packages/zingod

.include "crates.inc"

post-install:
	${INSTALL_DATA_DIR} ${PREFIX}/share/examples/zingod
	${SUBST_DATA} ${FILESDIR}/zingod.toml \
		${PREFIX}/share/examples/zingod/zingod.toml
	${INSTALL_DATA_DIR} ${PREFIX}/share/examples/login.conf.d
	${INSTALL_DATA} ${FILESDIR}/zingod.login \
		${PREFIX}/share/examples/login.conf.d/zingod

.include <bsd.port.mk>
