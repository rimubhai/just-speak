#!/bin/sh
# Makes the four pictures from release.html, all at once.
cd "$(dirname "$0")" || exit 1
C="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
shot() {
  "$C" --headless=new --user-data-dir="$(mktemp -d)" --hide-scrollbars --force-device-scale-factor=2 --virtual-time-budget=3000 --disable-sync --no-first-run --disable-default-apps \
    --window-size="$2" --screenshot="$PWD/bolo-2027-$1.png" "file://$PWD/release.html#$1" 2>&1 | grep written
}
shot feed-green 1080,1350 & shot feed-light 1080,1350 & shot wide-green 1200,630 & shot wide-light 1200,630 &
wait
