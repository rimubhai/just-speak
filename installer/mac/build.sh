#!/bin/sh
# Builds Just Speak.app and target/installer/JustSpeak.dmg, for Apple chips and Intel.
#
# Not signed by Apple: another Mac blocks the first start, and the user allows
# it in System Settings, Privacy & Security, Open Anyway. With an own signing
# certificate in the keychain macOS keeps the permissions between builds.
set -eu
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
cargo build --release --target aarch64-apple-darwin --target x86_64-apple-darwin

out=target/installer
app="$out/Just Speak.app"
rm -rf "$app" "$out/JustSpeak.dmg"
inside=$app/Contents
mkdir -p "$inside/MacOS" "$inside/Resources"
lipo -create -output "$inside/MacOS/just-speak" \
  target/aarch64-apple-darwin/release/just-speak target/x86_64-apple-darwin/release/just-speak
sed "s/@VERSION@/$version/g" installer/mac/Info.plist > "$inside/Info.plist"
cp assets/menu*.png LICENSE THIRD-PARTY-NOTICES.md "$inside/Resources/"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/JustSpeak.iconset"
for size in 16 32 128 256 512; do
  double=$((size * 2))
  sips -z $size $size assets/icon.png --out "$work/JustSpeak.iconset/icon_${size}x${size}.png" >/dev/null
  sips -z $double $double assets/icon.png --out "$work/JustSpeak.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$work/JustSpeak.iconset" -o "$inside/Resources/JustSpeak.icns"

name=${JUST_SPEAK_SIGN:-}
who=$(test -n "$name" && security find-identity -p codesigning 2>/dev/null | awk -v name="\"$name\"" 'index($0, name) { print $2; exit }' || true)
who=${who:--}
codesign --force --timestamp=none --sign "$who" --identifier dev.rimubhai.just-speak "$app"
codesign --verify --deep --strict "$app"

mkdir "$work/disk"
cp -R "$app" "$work/disk/"
ln -s /Applications "$work/disk/Applications"
hdiutil create -volname "Just Speak" -srcfolder "$work/disk" -ov -format ULFO "$out/JustSpeak.dmg" >/dev/null
hdiutil verify "$out/JustSpeak.dmg" 2>&1 | tail -n 1
ls -l "$out/JustSpeak.dmg"
shasum -a 256 "$out/JustSpeak.dmg"
