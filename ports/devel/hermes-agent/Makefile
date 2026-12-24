COMMENT =		self-improving AI agent for the terminal

GH_ACCOUNT =		NousResearch
GH_PROJECT =		hermes-agent
GH_TAGNAME =		v1.1.0
# the commit the tag points to, for the install stamp
HERMES_COMMIT =		064c0c9df2d1df27a813b5978bcd11fd757dcb2d

CATEGORIES =		devel

HOMEPAGE =		https://hermes-agent.nousresearch.com/

# MIT
PERMIT_PACKAGE =	Yes

MODULES =		lang/python

# Hermes runs from its source tree: it finds its skills, plugins and
# locales next to its code, and upstream refuses to build wheels outside
# Nix. So there is nothing to build; the tree is installed as it is.
NO_BUILD =		Yes
MODPY_BUILDDEP =	Yes
PKG_ARCH =		*

# The core dependencies from pyproject.toml, as the ports tree has them.
# The provider extras (anthropic, exa, firecrawl, fal, edge-tts, acp,
# mcp 2.x) are not in the ports tree; their tools say so when used.
# Hermes' own installs of missing modules are switched off by its
# command (files/hermes).
RUN_DEPENDS =		audio/py-mutagen \
			devel/py-certifi \
			devel/py-jsonschema \
			devel/py-openai \
			devel/py-pathspec \
			devel/py-prompt_toolkit \
			devel/py-ptyprocess \
			devel/py-pydantic \
			devel/py-rich \
			devel/py-setproctitle \
			devel/py-uvloop \
			devel/py-wcwidth \
			graphics/py-Pillow \
			graphics/py-qrcode \
			net/py-socks \
			net/py-websockets \
			security/py-cryptography \
			security/py-truststore \
			sysutils/py-croniter \
			sysutils/py-dotenv \
			sysutils/py-packaging \
			sysutils/py-psutil \
			textproc/py-defusedxml \
			textproc/py-markdown \
			textproc/py-ruamel.yaml \
			textproc/py-ruamel.yaml.clib \
			textproc/py-snowballstemmer \
			textproc/py-tiktoken \
			textproc/py-tomli_w \
			textproc/ripgrep \
			www/py-aiohttp \
			www/py-fastapi \
			www/py-httptools \
			www/py-httpx \
			www/py-jinja2 \
			www/py-jwt \
			www/py-python-multipart \
			www/py-requests \
			www/py-starlette \
			www/py-urllib3 \
			www/py-uvicorn

# Development, packaging and front-end sources that the installed agent
# does not use. The web dashboard and the Ink TUI need a Node.js build of
# web/ and ui-tui/ and are not part of this port.
HERMES_SKIP =		.[!.]* AGENTS.md CONTRIBUTING*.md Dockerfile README.*.md \
			SECURITY.es.md activate activate.fish activate.ps1 apps \
			contributors docker docker-compose*.yml evals flake.lock \
			flake.nix justfile lefthook.yml nix oxlint.config.shared.mts \
			package.json pnpm-lock.yaml pnpm-workspace.yaml ruff.toml \
			scripts/desktop_rig setup-hermes.ps1 setup-hermes.sh setup.py \
			tests tests-js ui-tui uv.lock web website

HERMES_DIR =		${PREFIX}/libexec/hermes-agent
HERMES_VENV =		${HERMES_DIR}/venv

do-install:
	cd ${WRKSRC} && rm -rf ${HERMES_SKIP}
	find ${WRKSRC} -name '*${PATCHORIG}' -delete
	${INSTALL_DATA_DIR} ${HERMES_DIR}
	cp -R ${WRKSRC}/* ${HERMES_DIR}/
	# The version comes from install-stamp.json. Its distribution names
	# who updates the tree; for one it does not know, "hermes update"
	# refuses and says to update with that tool.
	cd ${WRKSRC} && ${SETENV} GIT_DIR=/nonexistent ${MODPY_BIN} \
		scripts/write_install_stamp.py \
		-o ${WRKDIR}/install-stamp.json \
		--commit ${HERMES_COMMIT} --branch main \
		--base-version ${GH_TAGNAME:S/^v//} --distance 0 \
		--source openbsd-ports --update-mechanism external
	sed 's/"distribution": null/"distribution": "pkg_add"/' \
		${WRKDIR}/install-stamp.json >${HERMES_DIR}/install-stamp.json
	grep -q '"distribution": "pkg_add"' ${HERMES_DIR}/install-stamp.json
	# Hermes guards the prefix of the interpreter it runs from against
	# deletion. In a venv of its own that is the venv, not all of
	# ${LOCALBASE}. The modules come from the system's site-packages.
	${MODPY_BIN} -m venv --system-site-packages --without-pip ${HERMES_VENV}
	rm -f ${HERMES_VENV}/bin/[Aa]ctivate* ${HERMES_VENV}/lib64
	# Python 3.14 adds a link named pi-thon (with a Greek pi)
	find ${HERMES_VENV}/bin -name "*thon" ! -name python -delete
	sed -i '/^command = /d' ${HERMES_VENV}/pyvenv.cfg
	echo "import sys; sys.path.insert(0, '${TRUEPREFIX}/libexec/hermes-agent')" > \
		${HERMES_VENV}/lib/python${MODPY_VERSION}/site-packages/hermes-agent.pth
	${MODPY_COMPILEALL} -q -x '/(skills|optional-skills|scripts)/' \
		${HERMES_DIR}
	chown -R ${SHAREOWN}:${SHAREGRP} ${HERMES_DIR}
	find ${HERMES_DIR} -type d -exec chmod 755 {} +
	find ${HERMES_DIR} -type f -perm -100 -exec chmod 755 {} +
	find ${HERMES_DIR} -type f ! -perm -100 -exec chmod 644 {} +
	${SUBST_PROGRAM} ${FILESDIR}/hermes ${HERMES_VENV}/bin/hermes
	ln -s ${TRUEPREFIX}/libexec/hermes-agent/venv/bin/hermes ${PREFIX}/bin/hermes

.include <bsd.port.mk>
