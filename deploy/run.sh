#!/bin/sh
set -eu
umask 027
pid=
last=
stop_core() {
    if [ -n "$pid" ]; then
        kill "$pid" 2>/dev/null || true
        wait "$pid" || true
        pid=
    fi
}
trap 'stop_core; exit 0' TERM INT
while :; do
    if [ ! -f /config/core.json ] || [ "$(($(date +%s) - $(stat -c %Y /config/core.json)))" -gt 100 ]; then
        stop_core
        last=
        sleep 2
        continue
    fi
    hash=$(sha256sum /config/core.json | cut -d' ' -f1)
    if [ "$hash" != "$last" ] || [ -z "$pid" ] || ! kill -0 "$pid" 2>/dev/null; then
        stop_core
        cp /config/core.json /tmp/core.json
        xray run -test -c /tmp/core.json
        xray run -c /tmp/core.json &
        pid=$!
        last=$hash
        sleep 1
    fi
    if xray api statsquery --server=127.0.0.1:10085 -reset > /tmp/sample.json; then
        # Bounded private spool. Backend acknowledges each sample in its DB transaction.
        stamp=$(date +%s)
        { printf '{"time":%s,"config":"%s","stats":' "$stamp" "$hash"; cat /tmp/sample.json; echo '}'; } > /status/new
        mv /status/new "/status/$stamp.json"
        find /status -name '*.json' -mmin +15 -delete
    fi
    sleep 5
done
