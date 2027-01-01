#!/bin/sh
# Builds target/installer/JustSpeak-Setup.exe for 64-bit Windows 10 and 11, on a Mac
# or Linux with mingw-w64 and makensis.
set -eu
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
  cargo build --release --target x86_64-pc-windows-gnu
mkdir -p target/installer
# Opens Edge's page in the window; Microsoft lets everyone pass it on.
loader=$(ls -t target/x86_64-pc-windows-gnu/release/build/webview2-com-sys-*/out/x64/WebView2Loader.dll | head -n 1)
cp "$loader" target/x86_64-pc-windows-gnu/release/
makensis -V2 -DVERSION="$version" installer/windows/just-speak.nsi
ls -l target/installer/JustSpeak-Setup.exe
shasum -a 256 target/installer/JustSpeak-Setup.exe
