#!/bin/sh
# Packs the executables and the licenses in DIST, the files of a release, into
# DIST/fsl-testgen-npm.tgz, which `npx URL` runs. Nothing goes to the npm
# registry.
# Usage: scripts/npm_package.sh DIST VERSION
set -eu
dist=$(cd "$1" && pwd)
version=$2
source=$(cd "$(dirname "$0")/../npm" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R "$source/." "$work"
for name in linux-x64 linux-arm64 macos-arm64 windows-x64.exe; do
  cp "$dist/fsl-testgen-$name" "$work/bin/"
done
chmod 755 "$work"/bin/*
cp "$dist/LICENSE" "$dist/NOTICE" "$dist/THIRD-PARTY-LICENSES.txt" \
  "$dist/RUST-LIBRARY-LICENSES.html" "$work/"
cd "$work"
npm version --no-git-tag-version --allow-same-version "$version" >/dev/null
npm pack --silent >/dev/null
mv "fsl-testgen-$version.tgz" "$dist/fsl-testgen-npm.tgz"
