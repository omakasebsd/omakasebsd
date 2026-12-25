# only built and tested on 64-bit
ONLY_FOR_ARCHS =	${LP64_ARCHS}

COMMENT =		client provers of the routstr confidential protocol

# jooray/routstr-confidential at d02096e (2026-12-24, on main): protocol 3,
# 2PC split-public-3, the commit the nodes' cu-sidecar is built from. Upstream
# has no tags; the crates call themselves 0.1.0. The provers must speak the
# version of the node's sidecar, or requests fail with
# twopc_version_mismatch: pkg/README says how to move to a new commit.
COMMIT =		d02096e39fa0bd60c29e5bc2c74bc8390c9ae1ba
V =			0.1.0.20261224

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

# On arm64 the AES, PMULL and SHA-2 instructions are used only where
# cpufeatures detects them when the program runs, and it knows how to do
# that on Linux and Apple systems only, so on OpenBSD the provers ran on
# the portable code, at half the speed. patches/ teach both versions of
# cpufeatures to read the CPU's ID_AA64ISAR0 register from sysctl
# machdep.id_aa64isar0, for upstream too. Compiling with
# -C target-feature=+aes,+sha2 instead would stop the programs on arm64
# CPUs without these instructions. amd64 detects them with CPUID as it is.
# The aes 0.8 crate, which the provers use besides mpz2's aes 0.9, has its
# ARMv8 code (with the same detection) only with the aes_armv8 cfg.
MODCARGO_RUSTFLAGS +=	--cfg aes_armv8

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
