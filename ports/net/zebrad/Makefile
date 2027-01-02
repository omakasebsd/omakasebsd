ONLY_FOR_ARCHS =	${LP64_ARCHS}

COMMENT =		Zcash Foundation's full node

V =			8.0.1
DISTNAME =		zebrad-${V}
DISTFILES =		${DISTNAME}${EXTRACT_SUFX}{zebrad/${V}/download}
SITES =			https://crates.io/api/v1/crates/

CATEGORIES =		net

HOMEPAGE =		https://zfnd.org/zebra/

PERMIT_PACKAGE =	Yes

WANTLIB += ${MODCARGO_WANTLIB} ${COMPILER_LIBCXX} m

MODULES =		devel/cargo lang/clang
MODCLANG_COMPILER_LINKS = No

BUILD_DEPENDS =		devel/libgit2/libgit2 \
			devel/protobuf

CONFIGURE_STYLE =	cargo
SEPARATE_BUILD =	Yes
DPB_PROPERTIES =	parallel

MODCARGO_ENV +=		GIT_CEILING_DIRECTORIES=${WRKDIR} \
			LIBCLANG_PATH=${LOCALBASE}/llvm${MODCLANG_VERSION}/lib \
			LD_LIBRARY_PATH=${LOCALBASE}/llvm${MODCLANG_VERSION}/lib
MODCARGO_BUILD_ARGS =	--locked
MODCARGO_INSTALL_ARGS =	--locked
MODCARGO_TEST_ARGS =	--locked --lib
MODCARGO_LIBTEST_ARGS =	\
	--skip dropping_network_owner_stops_real_inbound_consumers \
	--skip call_sites_record_cataloged_metrics \
	--skip catalog_file_is_current \
	--skip queries_use_exported_series \
	--skip queries_use_series_labels \
	--skip error_events_carry_in_app_frames_for_suspect_commits

.include "crates.inc"

post-install:
	${INSTALL_DATA_DIR} ${PREFIX}/share/examples/zebrad
	${SUBST_DATA} ${FILESDIR}/zebrad.toml \
		${PREFIX}/share/examples/zebrad/zebrad.toml
	${INSTALL_DATA_DIR} ${PREFIX}/share/examples/login.conf.d
	${INSTALL_DATA} ${FILESDIR}/zebrad.login \
		${PREFIX}/share/examples/login.conf.d/zebrad

.include <bsd.port.mk>
