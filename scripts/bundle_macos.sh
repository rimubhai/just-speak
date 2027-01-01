#!/bin/sh
# Builds target/installer/Just Speak.app for the current macOS architecture.
set -eu
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
cargo build --release

out="target/installer"
app="$out/Just Speak.app"
inside="$app/Contents"

rm -rf "$app"
mkdir -p "$inside/MacOS" "$inside/Resources"

cp target/release/just-speak "$inside/MacOS/just-speak"
sed "s/@VERSION@/$version/g" installer/mac/Info.plist > "$inside/Info.plist"
cp assets/menu*.png LICENSE THIRD-PARTY-NOTICES.md "$inside/Resources/"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/JustSpeak.iconset"
for size in 16 32 128 256 512; do
  double=$((size * 2))
  sips -z "$size" "$size" assets/icon.png --out "$work/JustSpeak.iconset/icon_${size}x${size}.png" >/dev/null
  sips -z "$double" "$double" assets/icon.png --out "$work/JustSpeak.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$work/JustSpeak.iconset" -o "$inside/Resources/JustSpeak.icns"

sign_id=${JUST_SPEAK_SIGN:--}
codesign --force --timestamp=none --sign "$sign_id" --identifier dev.rimubhai.just-speak "$app"
codesign --verify --deep --strict "$app"

echo "Built: $app"
ls -lh "$inside/MacOS/just-speak"
