#!/usr/bin/env bash
# shellcheck disable=SC2015 # `test && pass || fail`: pass never fails
# Tests scripts/omacontrol-update and scripts/install_release.sh without touching your system:
# everything installs into a throwaway $HOME, from file:// "releases", and the conditional
# release-list requests (ETag / 304, rate limits) go to a local python3 HTTP server.
#
#   scripts/test_update.sh            # offline tests
#   scripts/test_update.sh --online   # + a dry run against the real GitHub release list
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/.." && pwd)"
failures=0
pass() { echo "ok   $*"; }
fail() { echo "FAIL $*"; failures=$((failures + 1)); }

# shellcheck source=scripts/omacontrol-update
source "$here/omacontrol-update"
set +e

# --- Version order --------------------------------------------------------------------------
check_cmp() {
    local got
    got="$(semver_cmp "$1" "$2")"
    if [ "$got" = "$3" ]; then pass "semver_cmp $1 $2 = $3"; else fail "semver_cmp $1 $2: got $got, want $3"; fi
}
check_cmp 0.10.0-beta 0.11.0-beta -1
check_cmp 0.9.16-beta 0.10.0-beta -1
check_cmp 1.0.0-beta 1.0.0 -1
check_cmp 1.0.0 1.0.0-beta 1
check_cmp v0.11.0-beta 0.11.0-beta 0
check_cmp 0.11.0-beta 0.10.9 1
check_cmp 1.0.0-alpha 1.0.0-beta -1
check_cmp 1.0.0-rc.2 1.0.0-rc.10 -1
check_cmp 1.0.0-rc 1.0.0-rc.1 -1
check_cmp 1.0.0+build.5 1.0.0 0
for bad in "" 1.2 1.2.3.4 latest v1.x.0; do
    if semver_valid "$bad"; then fail "semver_valid accepted '$bad'"; else pass "semver_valid rejects '$bad'"; fi
done

# --- Picking per channel --------------------------------------------------------------------
fixture='[
  {"tag_name": "v0.9.16-beta", "draft": false, "prerelease": true, "assets": [{"name": "a", "state": "uploaded"}]},
  {"tag_name": "v1.0.0", "draft": false, "prerelease": false},
  {"tag_name": "v1.1.0-beta", "draft": false, "prerelease": true},
  {"tag_name": "v1.2.0-beta", "draft": true, "prerelease": true},
  {"tag_name": "nightly", "draft": false, "prerelease": true},
  {"tag_name": "v2.0.0", "draft": false, "prerelease": true}
]'
compact="$(printf '%s' "$fixture" | tr -d '\n ')"
for json in "$fixture" "$compact"; do
    got="$(printf '%s\n' "$json" | list_releases | pick_release beta)"
    [ "$got" = v2.0.0 ] && pass "beta picks v2.0.0" || fail "beta picked '$got'"
    got="$(printf '%s\n' "$json" | list_releases | pick_release stable)"
    [ "$got" = v1.0.0 ] && pass "stable skips prereleases and drafts" || fail "stable picked '$got'"
done
got="$(printf '[{"tag_name": "v1.0.0-beta", "draft": false, "prerelease": true}]\n' | list_releases | pick_release stable)"
[ -z "$got" ] && pass "stable finds nothing among betas" || fail "stable picked '$got' among betas"

# --- Headers and rate limits ---------------------------------------------------------------
heads="$(mktemp)"
printf 'HTTP/1.1 302 Found\r\nETag: "old"\r\n\r\nHTTP/2 200\r\netag: W/"abc"\r\nX-RateLimit-Remaining: 0\r\n\r\n' >"$heads"
[ "$(header "$heads" ETag)" = 'W/"abc"' ] && pass "header reads the last response, any case" || fail "header: $(header "$heads" ETag)"
[ "$(header "$heads" x-ratelimit-remaining)" = 0 ] && pass "header strips CR" || fail "header CR"
[ -z "$(header "$heads" retry-after)" ] && pass "a missing header is empty" || fail "missing header"
rm -f "$heads"
check_limit() { # status remaining reset retry_after -> want (now = 1000)
    local got
    got="$(rate_limit_until "$1" "$2" "$3" "$4" 1000)"
    if [ "$got" = "$5" ]; then pass "rate_limit_until $1 '$2' '$3' '$4' = '$5'"; else fail "rate_limit_until $1 '$2' '$3' '$4': got '$got', want '$5'"; fi
}
check_limit 403 0 4600 "" 4600     # the primary limit waits for the reset
check_limit 429 "" "" 30 1030       # Retry-After wins
check_limit 403 12 4600 90 1090     # a secondary limit
check_limit 429 "" "" "" 1060       # no hint: a minute
check_limit 403 0 900 "" 1060       # a reset in the past: a minute
check_limit 403 12 4600 "" ""       # any other 403 isn't a rate limit
check_limit 500 "" "" "" ""

# --- Channel default ------------------------------------------------------------------------
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
config_dir="$tmp/no-config"
[ "$(update_channel 0.11.0-beta)" = beta ] && pass "a beta build follows beta" || fail "beta default"
[ "$(update_channel 1.0.0)" = stable ] && pass "a stable build follows stable" || fail "stable default"
mkdir -p "$config_dir" && echo " Stable" >"$config_dir/update-channel"
[ "$(update_channel 0.11.0-beta)" = stable ] && pass "the app's channel file wins" || fail "channel file ignored"

# --- Installing from fake releases ------------------------------------------------------------
make_release() { # $1 dir, $2 version, $3 "broken" for a binary that doesn't run
    local dir="$1" version="$2" stage="$tmp/stage-$2"
    mkdir -p "$stage" "$dir/v$version"
    if [ "${3:-}" = broken ]; then
        printf '#!/bin/sh\nexit 1\n' >"$stage/omacontrol"
    else
        printf '#!/bin/sh\necho "omacontrol %s"\n' "$version" >"$stage/omacontrol"
    fi
    printf '#!/bin/sh\necho host %s\n' "$version" >"$stage/omacontrol-host"
    printf '#!/bin/sh\necho netgrant\n' >"$stage/omacontrol-netgrant"
    echo png >"$stage/omacontrol.png"
    printf '[Desktop Entry]\nName=OmaControl\n' >"$stage/io.github.abraham_ukachi.omacontrol.desktop"
    cp "$root/scripts/install_release.sh" "$root/scripts/omacontrol-update" "$stage/"
    cp "$root/packaging/systemd/omacontrol-update.service" "$root/packaging/systemd/omacontrol-update.timer" "$stage/"
    chmod 755 "$stage/omacontrol" "$stage/omacontrol-host" "$stage/omacontrol-netgrant"
    tar -C "$stage" -czf "$dir/v$version/omacontrol-linux-x86_64.tar.gz" \
        omacontrol omacontrol-host omacontrol-netgrant omacontrol.png io.github.abraham_ukachi.omacontrol.desktop \
        install_release.sh omacontrol-update omacontrol-update.service omacontrol-update.timer
    (cd "$dir/v$version" && sha256sum omacontrol-linux-x86_64.tar.gz >SHA256SUMS)
}

run_update() { # env: FAKE_HOME, API, DL
    HOME="$FAKE_HOME" XDG_CONFIG_HOME="$FAKE_HOME/.config" XDG_RUNTIME_DIR="$FAKE_HOME/run" \
        OMACONTROL_UPDATE_API="$API" OMACONTROL_UPDATE_DOWNLOADS="$DL" PATH="$tmp/nobin:$PATH" \
        bash "$root/scripts/omacontrol-update" "$@"
}

mkdir -p "$tmp/nobin"
# No notify-send, systemctl or sudo in the tests: a stub that fails loudly for sudo.
printf '#!/bin/sh\necho "sudo must not run" >&2\nexit 99\n' >"$tmp/nobin/sudo"
printf '#!/bin/sh\nexit 1\n' >"$tmp/nobin/systemctl"
chmod 755 "$tmp/nobin/sudo" "$tmp/nobin/systemctl"

DL="file://$tmp/releases"
make_release "$tmp/releases" 0.10.0-beta
make_release "$tmp/releases" 0.11.0-beta
make_release "$tmp/releases" 0.12.0-beta broken
printf '[{"tag_name": "v0.11.0-beta", "draft": false, "prerelease": true}, {"tag_name": "v0.10.0-beta", "draft": false, "prerelease": true}]\n' >"$tmp/list.json"
API="file://$tmp/list.json"

FAKE_HOME="$tmp/home"
mkdir -p "$FAKE_HOME/.local/bin"
printf '#!/bin/sh\necho "omacontrol 0.10.0-beta"\n' >"$FAKE_HOME/.local/bin/omacontrol"
chmod 755 "$FAKE_HOME/.local/bin/omacontrol"

out="$(run_update --check 2>&1)"
[[ "$out" == *"update available: 0.10.0-beta -> 0.11.0-beta"* ]] && pass "--check sees 0.11.0-beta" || fail "--check: $out"
[ "$("$FAKE_HOME/.local/bin/omacontrol" --version)" = "omacontrol 0.10.0-beta" ] && pass "--check installs nothing" || fail "--check installed"

# A tampered tarball: the digest no longer matches.
good_sums="$(cat "$tmp/releases/v0.11.0-beta/SHA256SUMS")"
echo "0000000000000000000000000000000000000000000000000000000000000000  omacontrol-linux-x86_64.tar.gz" >"$tmp/releases/v0.11.0-beta/SHA256SUMS"
out="$(run_update --now 2>&1)"; rc=$?
if [ $rc != 0 ] && [[ "$out" == *"checksum mismatch"* ]] && [ "$("$FAKE_HOME/.local/bin/omacontrol" --version)" = "omacontrol 0.10.0-beta" ]; then
    pass "a checksum mismatch aborts and installs nothing"
else
    fail "checksum mismatch: rc=$rc $out"
fi
echo "${good_sums//omacontrol-linux/other}" >"$tmp/releases/v0.11.0-beta/SHA256SUMS"
out="$(run_update --now 2>&1)"; rc=$?
[ $rc != 0 ] && [[ "$out" == *"no entry"* ]] && pass "a missing SHA256SUMS entry aborts" || fail "missing entry: rc=$rc $out"
rm "$tmp/releases/v0.11.0-beta/SHA256SUMS"
out="$(run_update --now 2>&1)"; rc=$?
[ $rc != 0 ] && [[ "$out" == *"no SHA256SUMS"* ]] && pass "a missing SHA256SUMS aborts" || fail "missing sums: rc=$rc $out"
echo "$good_sums" >"$tmp/releases/v0.11.0-beta/SHA256SUMS"

out="$(run_update --now 2>&1)"; rc=$?
if [ $rc = 0 ] && [ "$("$FAKE_HOME/.local/bin/omacontrol" --version)" = "omacontrol 0.11.0-beta" ] &&
    [ -x "$FAKE_HOME/.local/bin/omacontrol-host" ] && [ -x "$FAKE_HOME/.local/bin/omacontrol-update" ] &&
    [ -f "$FAKE_HOME/.local/share/omacontrol/install_release.sh" ] &&
    [ -f "$FAKE_HOME/.local/share/applications/io.github.abraham_ukachi.omacontrol.desktop" ] &&
    [ ! -e "$FAKE_HOME/.local/bin/omacontrol.old" ]; then
    pass "--now installs 0.11.0-beta user-level"
else
    fail "--now: rc=$rc $out"
fi
[[ "$out" == *"network helper"* ]] && [[ "$out" != *"sudo must not run"* ]] && pass "the root-only helper is skipped and reported" || fail "helper: $out"
out="$(run_update --now 2>&1)"
[[ "$out" == *"up to date"* ]] && pass "a second run is up to date" || fail "second run: $out"

# A release whose binary doesn't run is rolled back.
printf '[{"tag_name": "v0.12.0-beta", "draft": false, "prerelease": true}]\n' >"$tmp/list.json"
out="$(run_update --now 2>&1)"; rc=$?
if [ $rc != 0 ] && [ "$("$FAKE_HOME/.local/bin/omacontrol" --version)" = "omacontrol 0.11.0-beta" ]; then
    pass "a broken release is rolled back"
else
    fail "rollback: rc=$rc $out"
fi

# The stable channel ignores betas.
mkdir -p "$FAKE_HOME/.config/omacontrol" && echo stable >"$FAKE_HOME/.config/omacontrol/update-channel"
out="$(run_update --check 2>&1)"
[[ "$out" == *"no stable release"* ]] && pass "the stable channel ignores betas" || fail "stable: $out"

# A concurrent run steps aside.
if command -v flock >/dev/null; then
    mkdir -p "$FAKE_HOME/run"
    exec 8>"$FAKE_HOME/run/omacontrol-update.lock"
    flock -n 8
    out="$(run_update --check 2>&1)"
    [[ "$out" == *"already running"* ]] && pass "the lock stops a second run" || fail "lock: $out"
    exec 8>&-
fi

# install_release.sh --no-auto-update removes the units.
mkdir -p "$FAKE_HOME/.config/systemd/user"
touch "$FAKE_HOME/.config/systemd/user/omacontrol-update.timer" "$FAKE_HOME/.config/systemd/user/omacontrol-update.service"
HOME="$FAKE_HOME" XDG_CONFIG_HOME="$FAKE_HOME/.config" PATH="$tmp/nobin:$PATH" bash "$root/scripts/install_release.sh" --no-auto-update >/dev/null
[ ! -e "$FAKE_HOME/.config/systemd/user/omacontrol-update.timer" ] && pass "--no-auto-update removes the timer" || fail "--no-auto-update"

# --- Conditional requests: ETag / 304, channel switches, rate limits ----------------------------
if command -v python3 >/dev/null; then
    cat >"$tmp/server.py" <<'PY'
import http.server, os, sys, time
root = sys.argv[1]
class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass
    def do_GET(self):
        with open(os.path.join(root, "requests"), "a") as log:
            log.write("%s %s\n" % (self.path, self.headers.get("If-None-Match", "-")))
        mode = open(os.path.join(root, "mode")).read().split()
        if mode[0] == "limit403":
            self.send_response(403)
            self.send_header("X-RateLimit-Remaining", "0")
            self.send_header("X-RateLimit-Reset", mode[1])
            self.end_headers()
            self.wfile.write(b'{"message": "API rate limit exceeded"}')
            return
        if mode[0] == "limit429":
            self.send_response(429)
            self.send_header("Retry-After", mode[1])
            self.end_headers()
            return
        if mode[0] == "error":
            self.send_response(500)
            self.end_headers()
            return
        body = open(os.path.join(root, "list.json"), "rb").read()
        etag = 'W/"%s"' % mode[1]
        if self.headers.get("If-None-Match") == etag:
            self.send_response(304)
            self.send_header("ETag", etag)
            self.end_headers()
            return
        self.send_response(200)
        self.send_header("ETag", etag)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
server = http.server.HTTPServer(("127.0.0.1", 0), Handler)
open(os.path.join(root, "port.tmp"), "w").write(str(server.server_port))
os.rename(os.path.join(root, "port.tmp"), os.path.join(root, "port"))
server.serve_forever()
PY
    srv="$tmp/srv"
    mkdir -p "$srv"
    echo "ok v1" >"$srv/mode"
    printf '[{"tag_name": "v0.11.0-beta", "draft": false, "prerelease": true}, {"tag_name": "v0.10.0-beta", "draft": false, "prerelease": true}]\n' >"$srv/list.json"
    python3 "$tmp/server.py" "$srv" &
    server_pid=$!
    trap 'kill "$server_pid" 2>/dev/null; rm -rf "$tmp"' EXIT
    for _ in $(seq 50); do [ -f "$srv/port" ] && break; sleep 0.1; done
    API="http://127.0.0.1:$(cat "$srv/port")/repos/abraham-ukachi/omacontrol/releases?per_page=10"
    requests() { wc -l <"$srv/requests" | tr -d ' '; }

    FAKE_HOME="$tmp/home-etag"
    mkdir -p "$FAKE_HOME/.local/bin" "$FAKE_HOME/.config/omacontrol"
    # The installed 0.10.0-beta notes every time it runs: a 304 must not even run it.
    printf '#!/bin/sh\necho run >>"%s"\necho "omacontrol 0.10.0-beta"\n' "$tmp/ran" >"$FAKE_HOME/.local/bin/omacontrol"
    chmod 755 "$FAKE_HOME/.local/bin/omacontrol"
    echo stable >"$FAKE_HOME/.config/omacontrol/update-channel"
    cache="$FAKE_HOME/.cache/omacontrol"

    out="$(run_update --timer 2>&1)"; rc=$?
    if [ $rc = 0 ] && [ -z "$out" ] && [ "$(cat "$cache/releases.etag")" = 'W/"v1"' ] &&
        [ "$(sed -n 1p "$srv/requests")" = "/repos/abraham-ukachi/omacontrol/releases?per_page=10 -" ]; then
        pass "--timer: first list fetched with per_page=10, ETag kept, nothing logged"
    else
        fail "--timer first run: rc=$rc '$out' $(cat "$srv/requests")"
    fi
    ran_before="$(wc -l <"$tmp/ran")"
    out="$(run_update --timer 2>&1)"; rc=$?
    if [ $rc = 0 ] && [ -z "$out" ] && [ "$(sed -n 2p "$srv/requests")" = '/repos/abraham-ukachi/omacontrol/releases?per_page=10 W/"v1"' ] &&
        [ "$(wc -l <"$tmp/ran")" = "$ran_before" ]; then
        pass "--timer: If-None-Match sent, the 304 ends the run silently without running omacontrol"
    else
        fail "--timer 304: rc=$rc '$out' $(cat "$srv/requests")"
    fi
    out="$(run_update --check 2>&1)"
    [[ "$out" == *"no stable release"* ]] && pass "--check answers a 304 from the kept list" || fail "--check on 304: $out"

    # A channel switch applies at the next run, even when the list hasn't changed (304).
    echo beta >"$FAKE_HOME/.config/omacontrol/update-channel"
    out="$(run_update --timer 2>&1)"; rc=$?
    if [ $rc = 0 ] && [[ "$out" == *"updated to 0.11.0-beta"* ]] && [[ "$(tail -1 "$srv/requests")" == *'W/"v1"' ]] &&
        [ "$("$FAKE_HOME/.local/bin/omacontrol" --version)" = "omacontrol 0.11.0-beta" ]; then
        pass "--timer: switching to beta installs 0.11.0-beta on a 304"
    else
        fail "channel switch: rc=$rc $out"
    fi
    out="$(run_update --timer 2>&1)"
    [ -z "$out" ] && pass "--timer: quiet once up to date" || fail "quiet after update: $out"

    # A new list (new ETag) is fetched in full and its ETag replaces the old one.
    echo "ok v2" >"$srv/mode"
    out="$(run_update --timer 2>&1)"
    [ -z "$out" ] && [ "$(cat "$cache/releases.etag")" = 'W/"v2"' ] && pass "a changed list replaces the ETag" || fail "new etag: $out"

    # A rate limit: wait until X-RateLimit-Reset, quietly, without asking again.
    reset=$(($(date +%s) + 3600))
    echo "limit403 $reset" >"$srv/mode"
    out="$(run_update --timer 2>&1)"; rc=$?
    [ $rc = 0 ] && [ -z "$out" ] && [ "$(cat "$cache/rate-limit-until")" = "$reset" ] &&
        pass "a 403 rate limit is kept until X-RateLimit-Reset, silently" || fail "403 limit: rc=$rc '$out'"
    before="$(requests)"
    out="$(run_update --timer 2>&1)"; rc=$?
    [ $rc = 0 ] && [ -z "$out" ] && [ "$(requests)" = "$before" ] &&
        pass "--timer doesn't ask GitHub again before the reset" || fail "asked during the limit: rc=$rc '$out'"
    out="$(run_update --check 2>&1)"
    [[ "$out" == *"rate limit"* ]] && [[ "$out" == *"up to date"* ]] && [ "$(requests)" = "$before" ] &&
        pass "--check answers from the last list while rate-limited" || fail "--check limited: $out"
    out="$(FAKE_HOME="$tmp/home-empty" OMACONTROL_UPDATE_INSTALLED=0.10.0-beta run_update --check 2>&1)"; rc=$?
    [ $rc != 0 ] && [[ "$out" == *"rate limit: try again after"* ]] &&
        pass "a rate limit with no kept list says when to retry" || fail "limited without a list: rc=$rc $out"
    rm -f "$cache/rate-limit-until"
    echo "limit429 120" >"$srv/mode"
    now=$(date +%s)
    run_update --timer >/dev/null 2>&1
    until="$(cat "$cache/rate-limit-until" 2>/dev/null || echo 0)"
    [ "$until" -ge $((now + 120)) ] && [ "$until" -le $((now + 125)) ] &&
        pass "a 429 waits for Retry-After" || fail "429: until=$until now=$now"
    rm -f "$cache/rate-limit-until"

    # Errors are logged once, not every minute.
    echo "error" >"$srv/mode"
    out1="$(run_update --timer 2>&1)"; rc=$?
    out2="$(run_update --timer 2>&1)"
    [ $rc = 0 ] && [[ "$out1" == *"HTTP 500"* ]] && [ -z "$out2" ] &&
        pass "a repeated error is logged once, without failing the unit" || fail "repeated error: '$out1' '$out2'"
    echo "ok v2" >"$srv/mode"
    run_update --timer >/dev/null 2>&1
    [ ! -e "$cache/last-error" ] && pass "a good run clears the error" || fail "last-error kept"
    kill "$server_pid" 2>/dev/null
    API="file://$tmp/list.json"
else
    fail "python3 is needed for the ETag tests"
fi

# --- Installing a release refreshes the timer ---------------------------------------------------
FAKE_HOME="$tmp/home-units"
units="$FAKE_HOME/.config/systemd/user"
mkdir -p "$units" "$tmp/unitbin"
printf '[Timer]\nOnBootSec=2min\nOnUnitActiveSec=6h\n' >"$units/omacontrol-update.timer"
cp "$root/packaging/systemd/omacontrol-update.service" "$units/"
printf '#!/bin/sh\necho "$*" >>"%s"\nexit 0\n' "$tmp/systemctl.log" >"$tmp/unitbin/systemctl"
chmod 755 "$tmp/unitbin/systemctl"
HOME="$FAKE_HOME" XDG_CONFIG_HOME="$FAKE_HOME/.config" PATH="$tmp/unitbin:$tmp/nobin:$PATH" \
    bash "$root/scripts/install_release.sh" --from "$tmp/releases/v0.11.0-beta/omacontrol-linux-x86_64.tar.gz" --user-only v0.11.0-beta >/dev/null 2>&1
if grep -q '^OnUnitActiveSec=1min$' "$units/omacontrol-update.timer" &&
    grep -q -- '--timer' "$units/omacontrol-update.service" &&
    grep -q 'daemon-reload' "$tmp/systemctl.log" &&
    grep -q -- '--no-block restart omacontrol-update.timer' "$tmp/systemctl.log"; then
    pass "an install replaces the 6-hour timer and restarts it"
else
    fail "unit refresh: $(cat "$tmp/systemctl.log" 2>/dev/null)"
fi
: >"$tmp/systemctl.log"
HOME="$FAKE_HOME" XDG_CONFIG_HOME="$FAKE_HOME/.config" PATH="$tmp/unitbin:$tmp/nobin:$PATH" \
    bash "$root/scripts/install_release.sh" --from "$tmp/releases/v0.11.0-beta/omacontrol-linux-x86_64.tar.gz" --user-only v0.11.0-beta >/dev/null 2>&1
! grep -q 'restart' "$tmp/systemctl.log" && pass "unchanged units leave the timer running" || fail "restarted unchanged units"

# The shipped timer: every minute, tight accuracy, no long random delay.
t="$root/packaging/systemd/omacontrol-update.timer"
grep -q '^OnBootSec=30s$' "$t" && grep -q '^OnUnitActiveSec=1min$' "$t" && grep -q '^AccuracySec=5s$' "$t" &&
    grep -q '^Persistent=true$' "$t" && ! grep -q '^RandomizedDelaySec' "$t" &&
    pass "the timer runs every minute" || fail "timer settings"

# --- Online: a dry run against the real release list -------------------------------------------
if [ "${1:-}" = --online ]; then
    out="$(HOME="$tmp/online" OMACONTROL_UPDATE_INSTALLED=0.0.1-beta OMACONTROL_UPDATE_CHANNEL=beta \
        bash "$root/scripts/omacontrol-update" --check 2>&1)"
    [[ "$out" == *"update available: 0.0.1-beta -> "* ]] && pass "online dry run: $out" || fail "online dry run: $out"
fi

if [ "$failures" -gt 0 ]; then
    echo "$failures test(s) failed"
    exit 1
fi
echo "all update tests passed"
