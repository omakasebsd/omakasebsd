#!/bin/sh
#
# Manage a patched part of the OpenBSD source in a scratch git repository.
#
# usage: src.sh [-s stack] init | refresh | status
#
#   init     Unpack the stack's part of the pinned release source into its
#            work directory, commit it as the tag "upstream" and apply the
#            stack's patches on top, one commit per patch.
#   refresh  Regenerate the stack's patches from the commits on top of
#            "upstream".
#   status   Show the commits on top of "upstream".
#
# There are three stacks:
#
#   installer  (the default) patches/ on distrib/, in work/src: the
#              installer, part of every OmakaseBSD install image.
#   try        try/patches/ on sys/, in work/src-try: the kernel of the
#              Try OmakaseBSD image only (build/try-image.sh). Installed
#              OmakaseBSD systems keep OpenBSD's kernel.
#   try-growfs try/growfs-patches/ on sbin/growfs/, in work/src-try-growfs:
#              the growfs(8) with which the Try image grows its root at the
#              first boot (try/mount_growfs). /sbin/growfs stays OpenBSD's.
#
# The work directory is a scratch git repository. Edit and commit there,
# then run "refresh" and commit the changed patches in this repository.

ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/scripts/lib.sh"

STACK=installer
if [ "${1-}" = -s ]; then
	[ $# -ge 2 ] || die "usage: src.sh [-s stack] init | refresh | status"
	STACK=$2
	shift 2
fi
# The part of the OpenBSD source tree a stack patches, the release file it
# comes from, and where the patches are.
case $STACK in
installer)
	SUBTREE=distrib
	TARBALL=src.tar.gz
	PATCHES=$ROOT/patches
	;;
try)
	SUBTREE=sys
	TARBALL=sys.tar.gz
	PATCHES=$ROOT/try/patches
	SRC=$WORK/src-try
	;;
try-growfs)
	SUBTREE=sbin/growfs
	TARBALL=src.tar.gz
	PATCHES=$ROOT/try/growfs-patches
	SRC=$WORK/src-try-growfs
	;;
*)	die "unknown stack $STACK; there are installer, try and try-growfs";;
esac

src_git() {
	git -C "$SRC" "$@"
}

init() {
	[ -e "$SRC" ] && die "$SRC exists; remove it to start over" \
	    "(run 'refresh' first if it has commits you want to keep)"

	"$ROOT/scripts/fetch.sh" $TARBALL

	mkdir -p "$SRC"
	# OpenBSD's tar(1) has no --exclude.
	tar -xzf "$DL/$TARBALL" -C "$SRC" "$SUBTREE"
	find "$SRC" -type d -name CVS -prune -exec rm -rf {} +

	git init -q -b main "$SRC"
	src_git add -A
	GIT_AUTHOR_DATE='2000-01-01T00:00:00Z' \
	GIT_COMMITTER_DATE='2000-01-01T00:00:00Z' \
	src_git -c user.name=OpenBSD -c user.email=upstream@invalid \
	    commit -q -m "OpenBSD $OPENBSD_VERSION $SUBTREE/"
	src_git tag upstream

	set -- "$PATCHES"/*.patch
	if [ -f "$1" ]; then
		# git am needs a committer; the patches keep their authors.
		if [ -n "$(src_git config user.name)" ]; then
			src_git am -q "$@"
		else
			src_git -c user.name=OmakaseBSD \
			    -c user.email=build@invalid am -q "$@"
		fi
	fi
	status
}

refresh() {
	[ -d "$SRC/.git" ] || die "$SRC does not exist; run 'init' first"
	if [ "${2-}" = --working-tree ]; then
		[ $# -eq 4 ] || die 'usage: refresh --working-tree filename subject'
		case $3 in */*|'') die 'expected a patch filename';; esac
		src_git diff --check HEAD
		src_git diff --quiet HEAD && die 'no tracked changes'
		{
			printf 'From: OmakaseBSD <build@invalid>\nDate: %s\nSubject: [PATCH] %s\n\n---\n' \
			    "$(date -R)" "$4"
			src_git diff --stat --patch HEAD
		} >"$PATCHES/$3.patch"
		return
	fi
	[ -z "$(src_git status --porcelain)" ] ||
		die "uncommitted changes in $SRC; commit them first"

	rm -f "$PATCHES"/*.patch
	src_git format-patch -q --zero-commit --no-signature -N \
	    -o "$PATCHES" upstream..HEAD
	ls "$PATCHES"
}

status() {
	[ -d "$SRC/.git" ] || die "$SRC does not exist; run 'init' first"
	echo "$SRC: OpenBSD $OPENBSD_VERSION plus" \
	    "$(src_git rev-list --count upstream..HEAD) patch(es)"
	src_git log --oneline upstream..HEAD
}

case ${1-} in
refresh)		refresh "$@";;
init|status)		"$1";;
*)			die "usage: src.sh [-s stack] init | refresh | status";;
esac
