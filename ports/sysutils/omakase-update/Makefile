COMMENT =	update an OmakaseBSD system: base patches, then packages

PKGNAME =	omakase-update-1.0
DISTFILES =

CATEGORIES =	sysutils

HOMEPAGE =	https://omakasebsd.org/

# ISC
PERMIT_PACKAGE =	Yes

PKG_ARCH =	*
NO_BUILD =	Yes
NO_TEST =	Yes

WRKDIST =	${WRKDIR}

# A package, so that every installed machine gets it and its changes with
# pkg_add -u: desktops as a dependency of Omarchy, whose update button
# runs it, and servers from the installer's list (upstream.conf).
do-install:
	${INSTALL_SCRIPT} ${FILESDIR}/omakase-update ${PREFIX}/sbin/

.include <bsd.port.mk>
