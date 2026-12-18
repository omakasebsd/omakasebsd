ONLY_FOR_ARCHS =	amd64

COMMENT =		command line and JSON-RPC client for Signal

V =			0.14.11
LIBSIGNAL_V =		0.108.8
PKGNAME =		signal-cli-${V}
REVISION =		0
CATEGORIES =		net
HOMEPAGE =		https://github.com/AsamK/signal-cli

SITES.cli =		${HOMEPAGE}/releases/download/v${V}/
DISTFILES.cli =		${PKGNAME}.tar.gz
DIST_TUPLE +=		github signalapp libsignal v${LIBSIGNAL_V} . \
			github signalapp boring signal-v5.4.0 ../boring \
			github signalapp SparsePostQuantumRatchet v1.7.0 ../spqr \
			github google boringssl d3bf4795ad5b79d646cddf2fec687da5b9b502db ../boring/boring-sys/deps/boringssl

PERMIT_PACKAGE =	Yes

WANTLIB +=		${MODCARGO_WANTLIB} ${COMPILER_LIBCXX} m

MODULES =		devel/cargo java
MODJAVA_VER =		25
BUILD_DEPENDS +=	archivers/zip devel/cmake/core,-main \
			devel/llvm/22,-main devel/protobuf devel/git,-main \
			devel/ninja
RUN_DEPENDS +=		databases/sqlite-jdbc

CONFIGURE_STYLE =	cargo
SEPARATE_BUILD =	Yes
DPB_PROPERTIES =	parallel
MAKE_ENV +=		LIBCLANG_PATH=${LOCALBASE}/llvm22/lib CMAKE_GENERATOR=Ninja
MODCARGO_RUSTFLAGS =	--cfg tokio_unstable
MODCARGO_BUILD_ARGS =	--locked -p libsignal-jni -p libsignal-jni-impl \
			--features log/release_max_level_info
MODCARGO_INSTALL =	No
MODCARGO_TEST =		No

CLI =			${WRKDIR}/${PKGNAME}
CLI_LIB =		${PREFIX}/lib/signal-cli
SUBST_VARS +=		JAVA_HOME

.include "crates.inc"

post-extract:
	rm ${CLI}/lib/sqlite-jdbc-*.jar
	zip -qd ${CLI}/lib/libsignal-client-${LIBSIGNAL_V}.jar \
	    '*.dll' '*.dylib' '*.so'
	gunzip ${CLI}/man/man*/*.gz

post-patch:
	sed -i '/^source = "git+/d' ${WRKSRC}/Cargo.lock

TEST_DEPENDS +=		databases/sqlite-jdbc
TEST_JAVA =		${JAVA_HOME}/bin/java --enable-native-access=ALL-UNNAMED \
			-Djava.library.path=${MODCARGO_TARGET_DIR}/release \
			-cp '${CLI}/lib/*:${LOCALBASE}/share/java/classes/sqlite-jdbc.jar'

do-test:
	${TEST_JAVA} ${FILESDIR}/SmokeTest.java
	${TEST_JAVA} org.asamk.signal.Main --config ${WRKDIR}/test-config listAccounts

do-install:
	${INSTALL_DATA_DIR} ${CLI_LIB}
	${INSTALL_DATA} ${CLI}/lib/*.jar ${CLI_LIB}/
	${INSTALL_PROGRAM} ${MODCARGO_TARGET_DIR}/release/libsignal_jni.so ${CLI_LIB}/
	${SUBST_PROGRAM} ${FILESDIR}/signal-cli ${PREFIX}/bin/signal-cli
	${INSTALL_MAN} ${CLI}/man/man1/* ${PREFIX}/man/man1/
	${INSTALL_MAN} ${CLI}/man/man5/* ${PREFIX}/man/man5/

.include <bsd.port.mk>
