# only built and tested on 64-bit
ONLY_FOR_ARCHS =	${LP64_ARCHS}

COMMENT =		LocalSend file sharing in the terminal

V =			1.19.1

DIST_TUPLE +=		github localsend localsend v${V} .
PKGNAME =		localsend-cli-${V}

CATEGORIES =		net

HOMEPAGE =		https://localsend.org/

# Apache 2.0
PERMIT_PACKAGE =	Yes

WANTLIB += ${MODCARGO_WANTLIB} m

MODULES =		devel/cargo

CONFIGURE_STYLE =	cargo
SEPARATE_BUILD =	Yes
DPB_PROPERTIES =	parallel

# the CLI is one package of the workspace
#
# patches/ has one change for OpenBSD, for upstream too: the TCP keepalive
# in packages/core/src/http/server/mod.rs calls socket2's `with_interval`,
# which socket2 only has where the OS has TCP_KEEPINTVL (not OpenBSD, so the
# build fails with E0599). Gating that one call with
# #[cfg(not(target_os = "openbsd"))] is all it takes; the connection still
# gets the 60 second idle time and the system's probe interval. Suggested
# upstream: localsend/localsend, packages/core, "Build on OpenBSD".
MODCARGO_INSTALL_TARGET_PATHS =	cli

.include "crates.inc"

.include <bsd.port.mk>
