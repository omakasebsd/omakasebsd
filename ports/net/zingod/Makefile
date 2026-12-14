# the bundled indexes map their files with 64-bit offsets
ONLY_FOR_ARCHS =	${LP64_ARCHS}

COMMENT =		Zcash light wallet indexer

V =			1.2.0

# zingod is not on crates.io. Five of its dependencies are forks
# that Cargo.lock takes from git; they come as distfiles of their own,
# and patches/ point Cargo.toml at them in modcargo-git/.
DIST_TUPLE +=		github zingolabs zingod v${V} .
DIST_TUPLE +=		github elicbarbieri zebra \
			ebabeee504850bb9dc0b9a76de158dbc68503220 \
			modcargo-git/zebra
DIST_TUPLE +=		github elicbarbieri librustzcash \
			605917a30e76ca2bfe8eda7d6bfef8b0314fb7e7 \
			modcargo-git/librustzcash
DIST_TUPLE +=		github elicbarbieri orchard \
			426f5c77a7e1eab302f1088db6ac7679865d7ee4 \
			modcargo-git/orchard
DIST_TUPLE +=		github elicbarbieri sapling-crypto \
			3c14da616116271fdf48ec032bbf31195e5f6c7f \
			modcargo-git/sapling-crypto
DIST_TUPLE +=		github elicbarbieri incrementalmerkletree \
			d5e07689456e0be0154934aa39d347a9e5f18765 \
			modcargo-git/incrementalmerkletree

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
