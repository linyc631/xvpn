#!/bin/sh
set -eu
# Only runtime artifacts are copied. Keep the server's existing configuration and secrets.
cd "$(dirname "$0")/.."
test -x bin/xvpn
test -s web/dist/index.html
export COPYFILE_DISABLE=1
# Forward optional SSH arguments so Jenkins can supply temporary credential files.
tar -czf - Caddyfile compose.yaml deploy/Dockerfile deploy/run.sh deploy/smoke.py web/dist/assets web/dist/index.html bin/xvpn |
 ssh "$@" root@"${SERVER:?set SERVER}" 'set -eu; cd /opt/xvpn
 stage=$(mktemp -d /opt/xvpn/release.XXXXXXXX)
 tar -xzf - -C "$stage"
 test -x "$stage/bin/xvpn"
 test -s "$stage/web/dist/index.html"
 mkdir -p deploy bin web/dist/assets
 cp "$stage"/deploy/* deploy/
 cp "$stage"/web/dist/assets/* web/dist/assets/
 mv "$stage"/bin/xvpn bin/xvpn
 mv "$stage"/web/dist/index.html web/dist/index.html
 mv "$stage"/compose.yaml "$stage"/Caddyfile .
 docker compose config -q
 docker compose up -d --build --force-recreate --wait --wait-timeout 90'
