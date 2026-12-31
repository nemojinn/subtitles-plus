#!/bin/sh
# package.sh <built mod>: makes the two zips in dist/. Needs zip.
# The one for VISE Manager has no installer in it, since the manager turns away
# archives with .cmd or .ps1 files.
set -eu
root=$(cd "$(dirname "$0")" && pwd)
version=1.4.0
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
crlf() { sed 's/\r*$/\r/' "$1" > "$2"; }
mkdir -p "$work/plugins" "$work/installer" "$root/dist"
cp "$1" "$work/plugins/SubtitlesPlus.asi"
mkdir "$work/plugins/SubtitlesPlus"
cp "$root"/data/*.bin "$root"/data/*.txt "$work/plugins/SubtitlesPlus/"
for language in "$root"/data/*/; do cp -r "${language%/}" "$work/plugins/SubtitlesPlus/"; done
crlf "$root/NativeSettings-SubtitlesPlus.xml" "$work/NativeSettings-SubtitlesPlus.xml"
crlf "$root/README.txt" "$work/README.txt"
crlf "$root/credits.txt" "$work/credits.txt"
crlf "$root/LICENSE" "$work/LICENSE.txt"
crlf "$root/installer/install.ps1" "$work/installer/install.ps1"
crlf "$root/installer/Install.cmd" "$work/Install.cmd"
crlf "$root/installer/Uninstall.cmd" "$work/Uninstall.cmd"
cp "$root/installer/install.sh" "$work/install.sh"
cd "$work"
rm -f "$root/dist/SubtitlesPlus-$version.zip" "$root/dist/SubtitlesPlus-$version-vise-manager.zip"
zip -qrX "$root/dist/SubtitlesPlus-$version.zip" .
zip -qrX "$root/dist/SubtitlesPlus-$version-vise-manager.zip" plugins NativeSettings-SubtitlesPlus.xml README.txt credits.txt LICENSE.txt
