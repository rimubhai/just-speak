#!/bin/sh
# Puts bolo.ferdousmikdad.com together in target/site.
#
#   rustup target add wasm32-unknown-unknown    # once
#   sh site/build.sh <version> <folder with Bolo.dmg and Bolo-Setup.exe>
#   cd site && npx wrangler dev --host localhost    # look at it here
#   cd site && npx wrangler deploy    # put it online
set -eu
version=$1
installers=$(cd "$2" && pwd)
cd "$(dirname "$0")/voice"
RUSTFLAGS="-C target-feature=+simd128" cargo build --release --target wasm32-unknown-unknown --target-dir ../../target/voice
cd ../..
python3 -I site/pack.py "$version" "$installers" target/voice/wasm32-unknown-unknown/release/voice.wasm target/site
du -sh target/site
