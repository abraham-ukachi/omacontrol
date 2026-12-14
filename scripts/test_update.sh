#!/usr/bin/env bash
# shellcheck disable=SC2015 # `test && pass || fail`: pass never fails
# Tests scripts/omacontrol-update and scripts/install_release.sh without touching your system:
# everything installs into a throwaway $HOME, from file:// "releases".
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
