#!/bin/sh
# Runs TGZ (scripts/npm_package.sh) the way the README says, by URL, from a
# server on this machine: with npx, and installed in a project.
# Usage: scripts/check_npx.sh TGZ VERSION [PYTHON]
set -eu
dist=$(cd "$(dirname "$1")" && pwd)
file=$(basename "$1")
version=$2
python=${3:-python3}
golden=$(cd "$(dirname "$0")/../tests/golden/requirements" && pwd)
port=8791
url=http://127.0.0.1:$port/$file
work=$(mktemp -d)
(cd "$dist" && exec "$python" -m http.server "$port" --bind 127.0.0.1) >"$work/server.log" 2>&1 &
server=$!
trap 'kill "$server" 2>/dev/null || true; rm -rf "$work"' EXIT
tries=0
until curl -fsS -o /dev/null "$url" 2>/dev/null; do
  tries=$((tries + 1))
  test "$tries" -lt 50 || { cat "$work/server.log"; exit 1; }
  sleep 0.2
done
# An empty cache: an earlier package under the same URL must not answer.
export npm_config_cache="$work/cache" npm_config_update_notifier=false
mkdir "$work/project"
cd "$work/project"
echo '{"name": "check-npx", "version": "1.0.0"}' > package.json
echo "npm $(npm --version)"

test "$(npx -y --allow-remote=root "$url" --version | tr -d '\r')" = "fsl-testgen $version"
for target in vitest pytest; do
  npx -y --allow-remote=root "$url" generate --target "$target" < "$golden/input.json" > out.txt
  cmp out.txt "$golden/$target"
done
status=0
npx -y --allow-remote=root "$url" generate --target no-such-target < "$golden/input.json" >/dev/null 2>&1 || status=$?
test "$status" = 2 || { echo "an unknown target must exit with 2, not $status"; exit 1; }

npm install --save-dev --allow-remote=root "$url" >/dev/null
test "$(npx --no-install fsl-testgen --version | tr -d '\r')" = "fsl-testgen $version"
echo "npx: ok"
