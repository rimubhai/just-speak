#!/bin/sh
# Makes the two black pictures from black.html, at once; "feed" or "wide" makes only that one.
cd "$(dirname "$0")" || exit 1
C="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
shot() {
  "$C" --headless=new --user-data-dir="$(mktemp -d)" --hide-scrollbars --force-device-scale-factor=2 --virtual-time-budget=3000 --disable-sync --no-first-run --disable-default-apps \
    --window-size="$2" --screenshot="$PWD/bolo-black-$1.png" "file://$PWD/black.html#$1" 2>&1 | grep written
}
[ "$1" = wide ] || shot feed 1080,1350 &
[ "$1" = feed ] || shot wide 1200,630 &
wait
