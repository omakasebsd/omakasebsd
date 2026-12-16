COMMENT =		coding agent with a rich terminal UI

MODGO_MODNAME =		github.com/charmbracelet/crush
MODGO_VERSION =		v1.0.0

DISTNAME =		crush-${MODGO_VERSION}
WRKDIST =		${WRKDIR}/${MODGO_MODNAME}@${MODGO_VERSION}

CATEGORIES =		devel

HOMEPAGE =		https://github.com/charmbracelet/crush

# FSL-1.1-MIT: free to use, change and redistribute, except to compete
# with Crush commercially; each release becomes MIT after two years
PERMIT_PACKAGE =	Yes

WANTLIB += c pthread

MODULES =		lang/go

MODGO_LDFLAGS +=	-X ${MODGO_MODNAME}/internal/version.Version=${MODGO_VERSION}

FANTASY =		charm.land/fantasy
FANTASY_VERSION =	v0.48.4
FANTASY_DIR =		${FANTASY}@${FANTASY_VERSION}
EXTRACT_ONLY +=		${MODGO_DIST_SUBDIR}/${FANTASY}/@v/${FANTASY_VERSION}.zip

post-patch:
	sed -i 's/^go 1\.27\.4$$/go 1.27.1/' ${WRKSRC}/go.mod \
	    ${WRKDIR}/${FANTASY_DIR}/go.mod
	echo 'replace ${FANTASY} => ../../../${FANTASY_DIR}' \
	    >> ${WRKSRC}/go.mod

.include "modules.inc"
.include <bsd.port.mk>
