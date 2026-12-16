COMMENT =		self-hosted Git forge

VERSION =		15.0.13
DISTNAME =		forgejo-src-${VERSION}
PKGNAME =		forgejo-${VERSION}
CATEGORIES =		www devel

HOMEPAGE =		https://forgejo.org/
SITES =			https://codeberg.org/forgejo/forgejo/releases/download/v${VERSION}/

PERMIT_PACKAGE =	Yes

WANTLIB +=		c pthread

MODULES =		lang/go
ALL_TARGET =		forgejo.org
MODGO_GO111MODULE =	on
GO_TAGS =		bindata sqlite sqlite_unlock_notify
MODGO_FLAGS +=		-mod=vendor -trimpath -tags "${GO_TAGS}"
MODGO_LDFLAGS +=	-X main.Version=${VERSION} \
			-X main.ForgejoVersion=${VERSION} \
			-X main.ReleaseVersion=${VERSION} \
			-X 'main.Tags=${GO_TAGS}' \
			-X forgejo.org/modules/setting.AppWorkPath=${LOCALSTATEDIR}/forgejo \
			-X forgejo.org/modules/setting.CustomConf=${SYSCONFDIR}/forgejo/app.ini

RUN_DEPENDS =		devel/git

do-install:
	${INSTALL_PROGRAM} ${MODGO_WORKSPACE}/bin/forgejo.org ${PREFIX}/sbin/forgejo
	${INSTALL_DATA_DIR} ${PREFIX}/share/examples/forgejo
	${INSTALL_DATA} ${FILESDIR}/app.ini ${PREFIX}/share/examples/forgejo/

.include <bsd.port.mk>
