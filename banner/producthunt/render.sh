#!/bin/sh
# Makes the five Product Hunt gallery pictures (2540x1520) and the logo from gallery.html.
cd "$(dirname "$0")" || exit 1
C="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
for n in 1 2 3 4 5; do
  "$C" --headless=new --user-data-dir="$(mktemp -d)" --hide-scrollbars --force-device-scale-factor=2 --virtual-time-budget=4000 --disable-sync --no-first-run --disable-default-apps \
    --window-size=1270,760 --screenshot="$PWD/gallery-$n.png" "file://$PWD/gallery.html#$n" 2>&1 | grep written &
done
wait
sips -z 480 480 ../../assets/icon.png --out logo.png >/dev/null
