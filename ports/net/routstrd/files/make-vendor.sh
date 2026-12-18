#!/bin/sh
#
# Make the vendor distfile of net/routstrd: the files of routstrd's npm
# dependencies that its Node bundle reads, with the routstr-sdk build it
# needs, so that the port builds offline with esbuild alone.
#
# usage: make-vendor.sh routstrd-commit sdk-commit output.tar.gz
#
# Maintainer tool, not run by the port. It needs git, bun, node, npm and
# network access; the result is architecture independent (JavaScript and
# WebAssembly, no native modules), so it can be made on any machine. The
# repositories can be given as $ROUTSTRD_REPO and $SDK_REPO (a URL or a
# local path), e.g. to vendor a commit before it is pushed.
#
# - The SDK is jooray/routstr-sdk at sdk-commit (no npm release has the
#   confidential transport yet), built with its own npm install.
# - routstrd's dependencies come from its bun.lock (bun install
#   --frozen-lockfile), which also applies its patches/ to them. The SDK
#   build replaces the npm release of @routstr/sdk.
# - esbuild bundles once, as the port does (scripts/build-node.sh), and
#   writes which files it read. Only those are kept, with the package.json
#   and licence files of their packages.

set -eu

[ $# -eq 3 ] || { echo "usage: $0 routstrd-commit sdk-commit output.tar.gz" >&2; exit 2; }
RCOMMIT=$1 SCOMMIT=$2
case $3 in /*) OUT=$3 ;; *) OUT=$PWD/$3 ;; esac

T=$(mktemp -d "${TMPDIR:-/tmp}/routstrd-vendor.XXXXXXXX")
trap 'rm -rf "$T"' EXIT INT TERM

git clone -q "${SDK_REPO:-https://github.com/jooray/routstr-sdk}" "$T/sdk"
git -C "$T/sdk" checkout -q "$SCOMMIT"
(cd "$T/sdk" && npm install --ignore-scripts --no-audit --no-fund &&
    npm run build && npm prune --omit=dev --no-audit --no-fund)

git clone -q "${ROUTSTRD_REPO:-https://github.com/jooray/routstrd}" "$T/routstrd"
git -C "$T/routstrd" checkout -q "$RCOMMIT"
cd "$T/routstrd"
bun install --frozen-lockfile --ignore-scripts
rm -rf node_modules/@routstr/sdk
mkdir node_modules/@routstr/sdk
cp -R "$T/sdk/package.json" "$T/sdk/dist" "$T/sdk/node_modules" \
    node_modules/@routstr/sdk/

ESBUILD=${ESBUILD:-node_modules/.bin/esbuild} \
    sh scripts/build-node.sh --metafile="$T/meta.json"

# The files esbuild read under node_modules, the package.json files of
# their packages (and of the packages above them), and licence files.
node -e '
const fs = require("fs"), path = require("path");
const inputs = Object.keys(JSON.parse(fs.readFileSync(process.argv[1])).inputs)
  .filter((f) => f.startsWith("node_modules/"));
const keep = new Set(inputs), pkgs = new Set();
for (const f of inputs) {
  let d = path.dirname(f);
  while (d !== "node_modules" && d !== ".") {
    if (fs.existsSync(path.join(d, "package.json"))) pkgs.add(d);
    d = path.dirname(d);
  }
}
for (const d of pkgs) {
  keep.add(path.join(d, "package.json"));
  for (const f of fs.readdirSync(d))
    if (/^(licen[cs]e|copying|notice)/i.test(f)) keep.add(path.join(d, f));
}
for (const f of ["LICENSE", "THIRD-PARTY-NOTICES.txt"])
  keep.add("node_modules/@routstr/sdk/dist/enclava-verifier/" + f);
fs.writeFileSync(process.argv[2], [...keep].sort().join("\n") + "\n");
' "$T/meta.json" "$T/files"

NAME=$(basename "$OUT" .tar.gz)
mkdir "$T/$NAME"
tar cf - -T "$T/files" | tar xf - -C "$T/$NAME"
cat > "$T/$NAME/VENDOR" <<EOF
routstrd	$RCOMMIT
routstr-sdk	$SCOMMIT
EOF
# Fixed owner and times; bsdtar(1) options.
find "$T/$NAME" -exec touch -t 202601010000 {} +
(cd "$T" && tar --uid 0 --gid 0 --uname root --gname wheel -cf - "$NAME" |
    gzip -9n > "$OUT")
echo "$OUT: $(wc -l < "$T/files") files"
