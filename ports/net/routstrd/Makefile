COMMENT =		Routstr client: pay-per-request AI paid with Cashu

# routstrd with the routstr-confidential client (protocol v3), on Node.js:
# jooray/routstrd, branch confidential-upstream-node, which is
# confidential-upstream with the Node runtime change on top.
V =			0.6.2
ROUTSTRD_COMMIT =	9b8f62786bf7bb4d96090b1be9d8e2d8ea8c5f64
DIST_TUPLE =		github jooray routstrd ${ROUTSTRD_COMMIT} .
PKGNAME =		routstrd-${V}
REVISION =		4

# The npm dependencies that the bundle reads, and the build of
# jooray/routstr-sdk (branch confidential-2pc) it needs, made by
# files/make-vendor.sh. No npm release of the SDK has the confidential
# transport yet.
SDK_COMMIT =		2f93c589a829350a298f01f3d1799aeddfd295f9
VENDOR_V =		${V}.20261220
VENDOR =		routstrd-vendor-${VENDOR_V}
SITES.vendor =		https://github.com/jooray/routstrd/releases/download/omakasebsd-${VENDOR_V}/
DISTFILES.vendor =	${VENDOR}.tar.gz

CATEGORIES =		net

HOMEPAGE =		https://github.com/Routstr/routstrd

# MIT; the bundled dependencies' licences are in THIRD-PARTY-LICENSES
PERMIT_PACKAGE =	Yes

# One JavaScript file, run by node; no native modules.
PKG_ARCH =		*

BUILD_DEPENDS =		devel/esbuild
# node:sqlite, without a flag, is in Node 22.13 and later.
# The confidential mode, on by default, runs cu-prover and cu-2pc from
# ${LOCALBASE}/libexec/routstr.
RUN_DEPENDS =		lang/node \
			security/routstr-confidential-provers

NO_TEST =		Yes

post-extract:
	mv ${WRKDIR}/${VENDOR}/node_modules ${WRKSRC}/

# The defaults the patch sets name the provers under LOCALBASE.
pre-configure:
	sed -i 's,@LOCALBASE@,${LOCALBASE},g' ${WRKSRC}/src/utils/config.ts

do-build:
	cd ${WRKSRC} && ${SETENV} ${MAKE_ENV} ESBUILD=${LOCALBASE}/bin/esbuild \
		sh scripts/build-node.sh
	cd ${WRKSRC}/node_modules && find . -name package.json \
	    ! -path '*/dist/*' | sort | while read p; do \
		d=$${p%/package.json}; \
		ls $$d | grep -iE '^(licen[cs]e|copying|notice)' | \
		while read l; do \
			echo "==== $${d#./}/$$l"; echo; cat $$d/$$l; echo; \
		done; \
	done > ${WRKDIR}/THIRD-PARTY-LICENSES

do-install:
	${INSTALL_DATA_DIR} ${PREFIX}/libexec/routstrd
	${INSTALL_DATA} ${WRKSRC}/dist/node/routstrd.mjs \
		${PREFIX}/libexec/routstrd/
	${SUBST_PROGRAM} ${FILESDIR}/routstrd ${PREFIX}/bin/routstrd
	${INSTALL_DATA_DIR} ${PREFIX}/share/doc/routstrd
	${INSTALL_DATA} ${WRKSRC}/README.md ${WRKSRC}/SECURITY.md \
		${WRKSRC}/docs/confidential-upstream.md \
		${WRKDIR}/THIRD-PARTY-LICENSES ${PREFIX}/share/doc/routstrd/
	${INSTALL_DATA} ${WRKSRC}/node_modules/@routstr/sdk/dist/enclava-verifier/LICENSE \
		${PREFIX}/share/doc/routstrd/ENCLAVA-VERIFIER-LICENSE
	${INSTALL_DATA} ${WRKSRC}/node_modules/@routstr/sdk/dist/enclava-verifier/THIRD-PARTY-NOTICES.txt \
		${PREFIX}/share/doc/routstrd/ENCLAVA-VERIFIER-THIRD-PARTY-NOTICES.txt

.include <bsd.port.mk>
