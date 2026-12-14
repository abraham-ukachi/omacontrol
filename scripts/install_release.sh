#!/usr/bin/env bash
# Installs a released OmaControl Linux build into ~/.local, so the launcher runs it.
#
#   scripts/install_release.sh                  # the newest release (prereleases included)
#   scripts/install_release.sh v0.6.1-beta      # a specific tag
#   scripts/install_release.sh --auto-update    # + the automatic updater (systemd user timer)
#   scripts/install_release.sh --no-auto-update # turn the automatic updater off again
#
# It also works piped, with nothing cloned:
#
#   curl -fsSL https://raw.githubusercontent.com/abraham-ukachi/omacontrol/main/scripts/install_release.sh | bash -s -- --auto-update
#
# The release tarball holds both app binaries, the network helper, the 512x512 icon, the
# desktop entry, this script and the updater (`omacontrol-update` and its systemd units).
# The download is checked against the release's SHA256SUMS when it has one, and the
# installed app and host daemon against the tarball's digests.
#
# Options:
#   --auto-update      also enable omacontrol-update.timer (checks every minute) and run one check now
#   --no-auto-update   disable and remove the timer and its units, and install nothing else
#   --from FILE        install this local tarball instead of downloading one
#   --user-only        skip every step that needs root (the network helper in /usr/local/lib);
#                      exits 3 after installing when the helper in the tarball differs from the
#                      installed one, so the caller can ask for a manual run (the updater does)
#   -h, --help         this help
#
# Everything lands in ~/.local and ~/.config; only the network helper needs sudo.
set -euo pipefail

repo="abraham-ukachi/omacontrol"
asset="omacontrol-linux-x86_64.tar.gz"
bin_dir="$HOME/.local/bin"
icon_dir="$HOME/.local/share/icons/hicolor/512x512/apps"
app_dir="$HOME/.local/share/applications"
share_dir="$HOME/.local/share/omacontrol"
unit_dir="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
helper_dir="/usr/local/lib/omacontrol"
desktop_file="io.github.abraham_ukachi.omacontrol.desktop"

# The directory this script runs from, when it runs from a file (not `curl | bash`).
script_dir=""
if [ -n "${BASH_SOURCE[0]:-}" ] && [ -f "${BASH_SOURCE[0]}" ]; then
    script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
fi

# Everything runs from main(), so `curl … | bash` reads the whole script before any of it
# runs (nothing below can swallow the rest of the piped script).
main() {
    tag=""
    from=""
    user_only=0
    auto_update=""

    usage() {
        echo "usage: install_release.sh [TAG] [--auto-update | --no-auto-update] [--from FILE] [--user-only]"
        echo "  (the comments at the top of scripts/install_release.sh explain each option)"
    }

    while [ $# -gt 0 ]; do
        case "$1" in
            --auto-update) auto_update=on ;;
            --no-auto-update) auto_update=off ;;
            --user-only) user_only=1 ;;
            --from)
                [ $# -ge 2 ] || { echo "--from needs a tarball" >&2; exit 2; }
                from="$2"
                shift
                ;;
            --from=*) from="${1#--from=}" ;;
            -h | --help) usage; exit 0 ;;
            -*) echo "unknown option: $1" >&2; exit 2 ;;
            *) tag="$1" ;;
        esac
        shift
    done

    sha() { sha256sum "$1" | cut -d' ' -f1; }

    disable_auto_update() {
        if command -v systemctl >/dev/null; then
            systemctl --user disable --now omacontrol-update.timer >/dev/null 2>&1 || true
        fi
        rm -f "$unit_dir/omacontrol-update.timer" "$unit_dir/omacontrol-update.service"
        if command -v systemctl >/dev/null; then
            systemctl --user daemon-reload >/dev/null 2>&1 || true
        fi
        echo "automatic updates are off (omacontrol-update.timer removed)"
    }

    if [ "$auto_update" = off ]; then
        disable_auto_update
        exit 0
    fi

    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT

    if [ -n "$from" ]; then
        [ -f "$from" ] || { echo "no such tarball: $from" >&2; exit 1; }
        tarball="$from"
        tag="${tag:-local tarball}"
    else
        if [ -z "$tag" ]; then
            # Not `releases/latest`: most releases here are `-beta` prereleases, and GitHub's
            # "latest" skips those. The release list is newest first, prereleases included.
            if command -v gh >/dev/null; then
                tag="$(gh api "repos/$repo/releases" --jq '.[0].tag_name')"
            else
                tag="$(curl -fsSL "https://api.github.com/repos/$repo/releases" |
                    sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -1)"
            fi
        fi
        if [ -z "$tag" ]; then
            echo "could not work out the latest release tag" >&2
            exit 1
        fi
        echo "fetching $tag..."
        base="https://github.com/$repo/releases/download/$tag"
        curl -fsSL -o "$work/$asset" "$base/$asset"
        # Releases from 0.11.0-beta on list every asset's digest in SHA256SUMS.
        if curl -fsSL -o "$work/SHA256SUMS" "$base/SHA256SUMS" 2>/dev/null; then
            expected="$(awk -v f="$asset" '{ n = $2; sub(/^\*/, "", n) } n == f { print $1; exit }' "$work/SHA256SUMS")"
            if [ -z "$expected" ]; then
                echo "SHA256SUMS of $tag has no entry for $asset" >&2
                exit 1
            fi
            if [ "$(sha "$work/$asset")" != "$expected" ]; then
                echo "checksum mismatch for $asset: SHA256SUMS says $expected" >&2
                exit 1
            fi
            echo "verified $asset against SHA256SUMS"
        fi
        tarball="$work/$asset"
    fi

    mkdir -p "$work/x"
    tar xzf "$tarball" -C "$work/x"
    x="$work/x"
    for file in omacontrol omacontrol-host omacontrol.png "$desktop_file"; do
        [ -f "$x/$file" ] || { echo "the tarball has no $file" >&2; exit 1; }
    done

    # Puts `src` at `dest` through a temporary file in the same directory and a rename: a running
    # binary keeps its old inode, and a failed copy never leaves half a file behind.
    place() {
        local mode="$1" src="$2" dest="$3"
        local tmp
        tmp="$(mktemp "$(dirname "$dest")/.$(basename "$dest").XXXXXX")"
        if ! install -m "$mode" "$src" "$tmp"; then
            rm -f "$tmp"
            return 1
        fi
        mv -f "$tmp" "$dest"
    }

    mkdir -p "$bin_dir" "$icon_dir" "$app_dir" "$share_dir"

    # The binaries are swapped together: the previous ones stay as `.old`, and a failure puts
    # them back.
    installed=()
    rollback() {
        local name
        for name in "${installed[@]}"; do
            if [ -f "$bin_dir/$name.old" ]; then
                mv -f "$bin_dir/$name.old" "$bin_dir/$name"
            else
                rm -f "$bin_dir/$name"
            fi
        done
        echo "install failed: restored the previous binaries" >&2
    }
    for name in omacontrol omacontrol-host; do
        if [ -f "$bin_dir/$name" ]; then
            cp -p "$bin_dir/$name" "$bin_dir/$name.old"
        else
            rm -f "$bin_dir/$name.old"
        fi
        installed+=("$name")
        if ! place 755 "$x/$name" "$bin_dir/$name" ||
            [ "$(sha "$x/$name")" != "$(sha "$bin_dir/$name")" ]; then
            rollback
            exit 1
        fi
    done
    if ! "$bin_dir/omacontrol" --version >/dev/null 2>&1; then
        echo "the new omacontrol does not run (omacontrol --version failed)" >&2
        rollback
        exit 1
    fi

    place 644 "$x/omacontrol.png" "$icon_dir/omacontrol.png"
    place 644 "$x/$desktop_file" "$app_dir/$desktop_file"

    # The updater and the installer it reuses (from the tarball, or this checkout for tarballs
    # older than 0.11.0-beta).
    find_part() {
        if [ -f "$x/$1" ]; then
            echo "$x/$1"
        elif [ -n "$script_dir" ] && [ -f "$script_dir/$2" ]; then
            echo "$script_dir/$2"
        fi
    }
    updater="$(find_part omacontrol-update omacontrol-update)"
    installer="$(find_part install_release.sh install_release.sh)"
    service="$(find_part omacontrol-update.service ../packaging/systemd/omacontrol-update.service)"
    timer="$(find_part omacontrol-update.timer ../packaging/systemd/omacontrol-update.timer)"
    [ -n "$updater" ] && place 755 "$updater" "$bin_dir/omacontrol-update"
    [ -n "$installer" ] && place 755 "$installer" "$share_dir/install_release.sh"

    if command -v update-desktop-database >/dev/null; then
        update-desktop-database "$app_dir" >/dev/null 2>&1 || true
    fi

    # The network helper must stay root-owned: the app runs it through the system
    # authentication dialog to open the host ports to private LAN ranges.
    helper_status=0
    if [ -f "$x/omacontrol-netgrant" ]; then
        if [ "$user_only" = 1 ]; then
            if [ ! -f "$helper_dir/omacontrol-netgrant" ] ||
                [ "$(sha "$x/omacontrol-netgrant")" != "$(sha "$helper_dir/omacontrol-netgrant")" ]; then
                echo "the network helper changed: it needs root, so it was not updated" >&2
                helper_status=3
            fi
        else
            sudo install -d "$helper_dir"
            sudo install -m 755 "$x/omacontrol-netgrant" "$helper_dir/omacontrol-netgrant"
            echo "allowing OmaControl through the firewall (private networks only)..."
            if ! sudo "$helper_dir/omacontrol-netgrant" allow; then
                echo "warning: could not open the host ports; open Settings › Omarchy host in OmaControl and allow network access." >&2
            fi
            if [ "$(sha "$x/omacontrol-netgrant")" != "$(sha "$helper_dir/omacontrol-netgrant")" ]; then
                echo "network helper digest mismatch" >&2
                exit 1
            fi
        fi
    fi

    rm -f "$bin_dir/omacontrol.old" "$bin_dir/omacontrol-host.old"
    echo "installed $tag to $bin_dir/omacontrol and $bin_dir/omacontrol-host"

    # The timer: installed on --auto-update, and refreshed on every install once it is there
    # (the updater installs through this script, so a release's new units reach the laptop
    # with that update): new unit files, a daemon-reload, and a restart of the timer so the
    # new schedule applies now rather than after the old one's next run.
    if [ "$auto_update" = on ] || [ -f "$unit_dir/omacontrol-update.timer" ]; then
        if [ -z "$service" ] || [ -z "$timer" ] || [ -z "$updater" ]; then
            echo "this release has no updater; install 0.11.0-beta or newer for automatic updates" >&2
            exit 1
        fi
        mkdir -p "$unit_dir"
        units_changed=0
        if ! cmp -s "$service" "$unit_dir/omacontrol-update.service" ||
            ! cmp -s "$timer" "$unit_dir/omacontrol-update.timer"; then
            units_changed=1
        fi
        place 644 "$service" "$unit_dir/omacontrol-update.service"
        place 644 "$timer" "$unit_dir/omacontrol-update.timer"
        if command -v systemctl >/dev/null; then
            systemctl --user daemon-reload
            if [ "$auto_update" = on ]; then
                systemctl --user enable omacontrol-update.timer
                systemctl --user restart omacontrol-update.timer
                echo "automatic updates are on: omacontrol-update.timer checks every minute"
                "$bin_dir/omacontrol-update" --now || true
            elif [ "$units_changed" = 1 ] && systemctl --user --quiet is-enabled omacontrol-update.timer 2>/dev/null; then
                # --no-block: this may run inside omacontrol-update.service, started by the timer.
                systemctl --user --no-block restart omacontrol-update.timer
                echo "refreshed omacontrol-update.timer: it now checks every minute"
            fi
        else
            echo "warning: no systemctl, so the timer could not be enabled" >&2
        fi
    fi

    exit "$helper_status"
}

main "$@"
