#!/usr/bin/env bash
# Installs a released OmaControl Linux build into ~/.local, so the launcher runs it.
#
#   scripts/install_release.sh            # the latest release
#   scripts/install_release.sh v0.6.1-beta  # a specific tag
#
# The release tarball holds both app binaries, the 512x512 icon and desktop entry. The
# installed app and host daemon are checked against the tarball's digests.
set -euo pipefail

repo="abraham-ukachi/omacontrol"
asset="omacontrol-linux-x86_64.tar.gz"
tag="${1:-}"
bin_dir="$HOME/.local/bin"
icon_dir="$HOME/.local/share/icons/hicolor/512x512/apps"
app_dir="$HOME/.local/share/applications"

if [ -z "$tag" ]; then
    # Not `releases/latest`: every release here is a `-beta` prerelease, and GitHub's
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

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

echo "fetching $tag..."
if command -v gh >/dev/null; then
    gh release download "$tag" --repo "$repo" --pattern "$asset" --dir "$work"
else
    curl -fsSL -o "$work/$asset" \
        "https://github.com/$repo/releases/download/$tag/$asset"
fi

tar xzf "$work/$asset" -C "$work"

mkdir -p "$bin_dir" "$icon_dir" "$app_dir"
install -m 755 "$work/omacontrol" "$bin_dir/omacontrol"
install -m 755 "$work/omacontrol-host" "$bin_dir/omacontrol-host"
install -m 644 "$work/omacontrol.png" "$icon_dir/omacontrol.png"
install -m 644 "$work/io.github.abraham_ukachi.omacontrol.desktop" \
    "$app_dir/io.github.abraham_ukachi.omacontrol.desktop"

# The network helper must stay root-owned: the app runs it through the system
# authentication dialog to open the host ports to private LAN ranges.
helper_dir="/usr/local/lib/omacontrol"
if [ -f "$work/omacontrol-netgrant" ]; then
    sudo install -d "$helper_dir"
    sudo install -m 755 "$work/omacontrol-netgrant" "$helper_dir/omacontrol-netgrant"
    echo "allowing OmaControl through the firewall (private networks only)..."
    if sudo "$helper_dir/omacontrol-netgrant" allow; then
        :
    else
        echo "warning: could not open the host ports; open Settings › Omarchy host in OmaControl and allow network access." >&2
    fi
fi

if command -v update-desktop-database >/dev/null; then
    update-desktop-database "$app_dir" >/dev/null 2>&1 || true
fi

built="$(sha256sum "$work/omacontrol" | cut -d' ' -f1)"
installed="$(sha256sum "$bin_dir/omacontrol" | cut -d' ' -f1)"
if [ "$built" != "$installed" ]; then
    echo "digest mismatch: installed $installed, release $built" >&2
    exit 1
fi
host_built="$(sha256sum "$work/omacontrol-host" | cut -d' ' -f1)"
host_installed="$(sha256sum "$bin_dir/omacontrol-host" | cut -d' ' -f1)"
if [ "$host_built" != "$host_installed" ]; then
    echo "host daemon digest mismatch: installed $host_installed, release $host_built" >&2
    exit 1
fi
if [ -f "$work/omacontrol-netgrant" ]; then
    helper_built="$(sha256sum "$work/omacontrol-netgrant" | cut -d' ' -f1)"
    helper_installed="$(sha256sum "$helper_dir/omacontrol-netgrant" | cut -d' ' -f1)"
    if [ "$helper_built" != "$helper_installed" ]; then
        echo "network helper digest mismatch: installed $helper_installed, release $helper_built" >&2
        exit 1
    fi
fi

echo "installed $tag to $bin_dir/omacontrol and $bin_dir/omacontrol-host"
