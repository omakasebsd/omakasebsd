#!/bin/sh
set -eu

ROOT=$(cd "$(dirname "$0")/.." && pwd)
JAR=${TLA2TOOLS_JAR:-$ROOT/work/tla2tools.jar}
JAVA=${JAVA:-java}
CFG=${1:-Installer.cfg}

if [ ! -f "$JAR" ]; then
	echo "tla2tools.jar not found at $JAR" >&2
	echo "Set TLA2TOOLS_JAR or copy tla2tools.jar into work/." >&2
	exit 1
fi

cd "$ROOT/formal"
exec "$JAVA" -XX:+UseParallelGC -cp "$JAR" tlc2.TLC \
	-config "$CFG" Installer.tla
