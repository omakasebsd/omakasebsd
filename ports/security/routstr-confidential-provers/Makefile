# only built and tested on 64-bit
ONLY_FOR_ARCHS =	${LP64_ARCHS}

COMMENT =		client provers of the routstr confidential protocol

# jooray/routstr-confidential at 1318fbb (2026-12-08, on main): protocol 3,
# 2PC split-public-3, the commit the nodes' cu-sidecar is built from. Upstream
# has no tags; the crates call themselves 0.1.0. The provers must speak the
# version of the node's sidecar, or requests fail with
# twopc_version_mismatch: pkg/README says how to move to a new commit.
COMMIT =		1318fbb0ccd2304f83ce802d4d727560801f09dc
V =			0.1.0.20261208

# mpz2, the MPC and VOLE-ZK library, is a fork that crypto/Cargo.lock takes
# from git at this commit (zkbench/Cargo.toml and twopc/Cargo.toml name
# it). It comes as a distfile of its own; patches/ point the Cargo.toml
# files at it in modcargo-git/ and drop its source from Cargo.lock. That
# is beside crypto/, not in it: mpz2 is a Cargo workspace of its own.
MPZ2_COMMIT =		eba78e02cb237cf1501ff0d8a492ef5fc849e135

DIST_TUPLE +=		github jooray routstr-confidential ${COMMIT} .
DIST_TUPLE +=		github jooray mpz2 ${MPZ2_COMMIT} \
			modcargo-git/mpz2
PKGNAME =		routstr-confidential-provers-${V}

CATEGORIES =		security net

HOMEPAGE =		https://github.com/jooray/routstr-confidential

# MIT; mpz2 MIT or Apache 2.0
PERMIT_PACKAGE =	Yes

WANTLIB += ${MODCARGO_WANTLIB} m

MODULES =		devel/cargo

CONFIGURE_STYLE =	cargo
SEPARATE_BUILD =	Yes
DPB_PROPERTIES =	parallel

# The Cargo workspace is crypto/. It also has the node's cu-sidecar
# (relay/), which is not built: the client needs only these two.
WRKSRC =		${WRKDIST}/crypto
MODCARGO_BUILD_ARGS =	-p zkbench --bin cu-prover -p twopc --bin cu-2pc
MODCARGO_TEST_ARGS =	-p zkbench -p twopc

# --version prints the commit, which build.rs takes from git otherwise
MAKE_ENV +=		CU_BUILD_COMMIT=${COMMIT:C/^(.{12}).*/\1/}

.include "crates.inc"

# routstrd looks for them here; cu-2pc is found next to cu-prover
do-install:
	${INSTALL_DATA_DIR} ${PREFIX}/libexec/routstr
.for _b in cu-prover cu-2pc
	${INSTALL_PROGRAM} ${MODCARGO_TARGET_DIR}/release/${_b} \
		${PREFIX}/libexec/routstr/
.endfor

.include <bsd.port.mk>
