#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../.."
app=dist/DeskCat.app
codesign --verify --strict "$app"
version=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")
arch=$(lipo -archs "$app/Contents/MacOS/DeskCat")
target="dist/DeskCat-$version-$arch.dmg"
work=$(mktemp -d "$PWD/dist/.dmg.XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/install"
ditto "$app" "$work/install/DeskCat.app"
ln -s /Applications "$work/install/Applications"
hdiutil create -quiet -volname "DeskCat $version" -srcfolder "$work/install" -fs HFS+ -format UDZO "$work/DeskCat.dmg"
if [[ -n "${DESKCAT_SIGN_IDENTITY:-}" && "$DESKCAT_SIGN_IDENTITY" != - ]]; then
    codesign --timestamp --sign "$DESKCAT_SIGN_IDENTITY" "$work/DeskCat.dmg"
fi
hdiutil verify -quiet "$work/DeskCat.dmg"
mv "$work/DeskCat.dmg" "$target"
echo "$target"
