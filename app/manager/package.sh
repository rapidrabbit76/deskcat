#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../.."
test "$(uname -m)" = arm64
cargo +nightly build --release --locked --manifest-path app/manager/Cargo.toml
app=dist/DeskCat.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 app/manager/target/release/deskcat-manager "$app/Contents/MacOS/DeskCat"
cp app/manager/Info.plist "$app/Contents/Info.plist"
cp app/manager/DeskCat.icns LICENSE "$app/Contents/Resources/"
for lang in ko en ja zh-Hans zh-Hant; do
    dest="$app/Contents/Resources/$lang.lproj"
    mkdir -p "$dest"
    cp "app/manager/locales/$lang.lproj/InfoPlist.strings" "$dest/"
    plutil -lint "$dest/InfoPlist.strings"
done
hooks="$app/Contents/Resources/hooks"
mkdir -p "$hooks/opencode"
cp app/hooks/{install.py,deskcat-event} "$hooks/"
cp app/hooks/opencode/{package.json,server.js} "$hooks/opencode/"
plutil -lint "$app/Contents/Info.plist"
if [[ -n "${DESKCAT_SIGN_IDENTITY:-}" && "$DESKCAT_SIGN_IDENTITY" != - ]]; then
    codesign --force --options runtime --timestamp --sign "$DESKCAT_SIGN_IDENTITY" "$app"
else
    echo 'Using an ad hoc signature for local development.' >&2
    codesign --force --sign - "$app"
fi
codesign --verify --strict --verbose "$app"
python3 - <<'PY'
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

app = Path('dist/DeskCat.app')
archive = Path('dist/DeskCat-macOS-arm64.zip')
tmp = archive.with_suffix('.tmp')
with ZipFile(tmp, 'w', compression=ZIP_DEFLATED) as out:
    for path in ['app/hooks/install.py', 'app/hooks/deskcat-event', 'app/hooks/opencode/package.json', 'app/hooks/opencode/server.js']:
        out.write(path, f'DeskCat/{path.removeprefix("app/")}')
    for file in app.rglob('*'):
        if file.is_file():
            out.write(file, 'DeskCat' / file.relative_to('dist'))
    images = sorted([*Path('docs').glob('*.png'), *Path('docs').glob('*.gif'), *Path('site/assets').glob('en-*.webp')])
    for path in ['README.md', 'README.ko.md', 'LICENSE', 'dist/deskcat', 'dist/deskcat-app.bin', *map(str, images)]:
        out.write(path, f'DeskCat/{path}')
tmp.replace(archive)
PY
bash app/manager/dmg.sh
