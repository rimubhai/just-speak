#!/bin/sh
# Installs a .desktop autostart entry for Just Speak on Linux.
set -eu
cd "$(dirname "$0")/.."

bin_dir="${XDG_BIN_HOME:-$HOME/.local/bin}"
app_dir="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
autostart_dir="${XDG_CONFIG_HOME:-$HOME/.config}/autostart"

mkdir -p "$bin_dir" "$app_dir" "$autostart_dir"
if [ -f "target/release/just-speak" ]; then
  install -m 755 target/release/just-speak "$bin_dir/just-speak"
else
  echo "Warning: target/release/just-speak not found. Build it first on Linux with cargo build --release."
fi

cat > "$app_dir/dev.rimubhai.just-speak.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Just Speak
Comment=Private local voice-to-text powered by TinyASR
Exec=$bin_dir/just-speak --quiet
Icon=just-speak
Terminal=false
Categories=Utility;Audio;
EOF

cp "$app_dir/dev.rimubhai.just-speak.desktop" "$autostart_dir/dev.rimubhai.just-speak.desktop"
echo "Installed desktop entry to $app_dir/dev.rimubhai.just-speak.desktop"
