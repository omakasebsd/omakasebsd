COMMENT =	OmakaseBSD's defaults for Firefox, with uBlock Origin

# The newest uBlock Origin on addons.mozilla.org, signed by Mozilla. It only
# seeds new profiles: from there Firefox keeps it up to date on its own.
UBO_V =		1.78.0
UBO_FILE =	5440433

DISTNAME =	ublock_origin-${UBO_V}
PKGNAME =	omakasebsd-firefox-1.0
REVISION =	0
EXTRACT_SUFX =	.xpi
EXTRACT_ONLY =
WRKDIST =	${WRKDIR}

CATEGORIES =	www

HOMEPAGE =	https://omakasebsd.org/

# uBlock Origin: GPLv3
PERMIT_PACKAGE =	Yes

SITES =		https://addons.mozilla.org/firefox/downloads/file/${UBO_FILE}/

RUN_DEPENDS =	www/mozilla-firefox

PKG_ARCH =	*
NO_BUILD =	Yes
NO_TEST =	Yes

FF_DIR =	${PREFIX}/lib/firefox

# Firefox reads every *.js in defaults/pref of its install directory as
# default preferences, and copies each add-on in distribution/extensions
# into a profile when it creates it. The file name is the add-on's id.
do-install:
	${INSTALL_DATA_DIR} ${FF_DIR}/defaults/pref \
	    ${FF_DIR}/distribution/extensions
	${INSTALL_DATA} ${FILESDIR}/omakasebsd.js ${FF_DIR}/defaults/pref/
	${INSTALL_DATA} ${FULLDISTDIR}/${DISTNAME}${EXTRACT_SUFX} \
	    ${FF_DIR}/distribution/extensions/uBlock0@raymondhill.net.xpi

.include <bsd.port.mk>
