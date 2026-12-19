COMMENT =		unofficial GUI client for Signal instant messenger

V =			0.23.1
DISTNAME =		flare-${V}
PKGNAME =		flare-messenger-${V}
REVISION =		0
CATEGORIES =		net

HOMEPAGE =		https://mobile.schmidhuberj.de/flare
SITES =	https://gitlab.com/api/v4/projects/37464215/packages/generic/flare/${V}/
EXTRACT_SUFX =		.tar.xz

PERMIT_PACKAGE =	Yes

COMPILER =		base-clang ports-gcc
COMPILER_LANGS =	c

WANTLIB += ${MODRUST_WANTLIB} adwaita-1 gdk_pixbuf-2.0
WANTLIB += gio-2.0 glib-2.0 gobject-2.0 gtk-4 gtksourceview-5
WANTLIB += intl m pango-1.0 spelling-1 sqlcipher

MODULES =		devel/meson \
			devel/dconf \
			lang/rust

BUILD_DEPENDS =		databases/sqlite3 \
			devel/gettext,-tools \
			devel/protobuf \
			x11/blueprint-compiler \
			x11/gnome/libsecret
RUN_DEPENDS =		devel/desktop-file-utils \
			x11/gnome/libsecret \
			x11/gtk+4,-guic
LIB_DEPENDS =		databases/sqlcipher \
			textproc/libspelling \
			x11/gnome/libadwaita \
			x11/gtk+4 \
			x11/gtksourceview5

DPB_PROPERTIES =	parallel
MAKE_ENV +=		CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=${MAKE_JOBS} \
			GETTEXT_DIR=${LOCALBASE} LIBSQLITE3_SYS_USE_PKG_CONFIG=1

post-patch:
	cd ${WRKSRC}/vendor/flare-types && \
	    sed -i 's/a6388d4deccde58a75d1f68f57eaf2452ffc2e00cdd6c37065a634a5e7a5adb4/df53714ab727fd843f0f767ebe7b97fbf084b944a4f8666db0736c5c3232f2fe/' \
	    .cargo-checksum.json

pre-configure:
	mkdir -p ${WRKBUILD}/.cargo
	sed 's|"vendor"|"${WRKSRC}/vendor"|' ${WRKSRC}/.cargo/config \
		> ${WRKBUILD}/.cargo/config.toml

.include <bsd.port.mk>
